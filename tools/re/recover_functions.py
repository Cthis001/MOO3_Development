"""Add the functions the Ghidra index leaves out.

The exe carries its own list of functions: the CodeWarrior exception table at
0x8d0000, one (address, info) pair for each of 16,161 functions, sorted by address.
Ghidra's analysis found most of them, but code reached only through a method table or
a callback can be missing from the index, and the method lists in vtables.json stop at
the first empty slot or second base of a table, so later methods are missing there too. This disassembles each missing one from the
player's own exe, up to the next entry, for its size, calls and strings, and writes
the index again with them added (same columns); a function handed on by its address
(a callback) counts as called. It also writes the method lists again, past those.

Usage: python tools/re/recover_functions.py moo3.exe out/functions_<date>.tsv out/functions_full.tsv \
           out/vtables.json out/vtables_full.json
The output stays outside the repo, like the index itself.
"""
import collections, json, os, re, struct, sys

import pefile
from capstone import CS_ARCH_X86, CS_GRP_CALL, CS_GRP_JUMP, CS_GRP_RET, CS_MODE_32, Cs
from capstone.x86 import X86_OP_IMM, X86_OP_MEM

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from coverage import load_functions  # noqa: E402

exe, src, dst, vsrc, vdst = sys.argv[1:6]
pe = pefile.PE(exe)
base = pe.OPTIONAL_HEADER.ImageBase
img = pe.get_memory_mapped_image()
T0, T1 = base + 0x1000, base + 0x3fc000          # code
TABLE, COUNT = 0x8d0000, 16161                   # the exception table
D0, D1 = base + 0x3fc000, base + 0x5b0000        # constants, tables and data
u32 = lambda va: struct.unpack_from('<I', img, va - base)[0]
md = Cs(CS_ARCH_X86, CS_MODE_32)
md.detail = True

F = load_functions(src)
starts = sorted(a for a in F if a < T1)
table = [u32(TABLE + 8 * i) for i in range(COUNT)]
if table != sorted(set(table)) or not all(T0 <= a < T1 for a in table):
    raise SystemExit('the exception table is not where this exe should have it')
used = bytearray(T1 - T0)
for a in starts:
    n = min(F[a]['size'], T1 - a)
    used[a - T0:a - T0 + n] = b'\1' * n
hole = lambda va: T0 <= va < T1 and not used[va - T0]


def string_at(va):
    if not D0 <= va < D1:
        return None
    end = img.find(b'\0', va - base, va - base + 120)
    s = img[va - base:end] if end > 0 else b''
    return s.decode('ascii') if len(s) >= 4 and re.fullmatch(rb'[\x20-\x7e]+', s) else None


in_table = set(table)
known = set(F) | in_table


def walk(start, end):
    """Recursive descent of one function: its instructions, calls and strings."""
    todo, seen, calls, strs = [start], {}, [], []
    while todo:
        va = todo.pop()
        while start <= va < end and hole(va) and va not in seen:
            ins = next(md.disasm(img[va - base:va - base + 16], va, 1), None)
            if ins is None:
                break
            seen[va] = ins.size
            for op in ins.operands:
                if op.type == X86_OP_IMM and (op.imm & 0xffffffff) in in_table and ins.mnemonic in ('push', 'mov'):
                    calls.append(op.imm & 0xffffffff)
                v = op.imm if op.type == X86_OP_IMM else op.mem.disp if op.type == X86_OP_MEM else 0
                s = string_at(v & 0xffffffff)
                if s:
                    strs.append(s)
            imm = ins.operands[0].imm & 0xffffffff if ins.operands and ins.operands[0].type == X86_OP_IMM else None
            if ins.group(CS_GRP_CALL):
                if imm:
                    calls.append(imm)
            elif ins.group(CS_GRP_JUMP):
                if imm:
                    if start <= imm < end:
                        todo.append(imm)
                    elif imm in known:
                        calls.append(imm)          # a tail call
                elif ins.operands[0].type == X86_OP_MEM and ins.operands[0].mem.index:
                    t = ins.operands[0].mem.disp & 0xffffffff
                    while D0 <= t < D1 and T0 <= u32(t) < T1:
                        if start <= u32(t) < end:
                            todo.append(u32(t))
                        t += 4
                if ins.mnemonic == 'jmp':
                    break
            elif ins.group(CS_GRP_RET):
                break
            va += ins.size
    return seen, calls, strs


found = {}
for a, end in zip(table, table[1:] + [T1]):
    if a in F:
        continue
    used[a - T0:end - T0] = bytes(end - a)         # an index entry that ran into this one gives way
    seen, calls, strs = walk(a, end)
    for va, n in seen.items():
        used[va - T0:va - T0 + n] = b'\1' * n
    found[a] = dict(size=sum(seen.values()), calls=calls, strings=strs)

# method tables: [type info, 0, slot 0, slot 1, ...]. An empty slot is 0. A class with a second base has that
# base's methods after [type info, minus its offset]; slots count on through it. The next table ends it.
vt = json.load(open(vsrc))
heads = {int(x['vtable'], 16) for tabs in vt.values() for x in tabs}
more = 0
for tabs in vt.values():
    for x in tabs:
        p, slots = int(x['vtable'], 16) + 8, []
        while p not in heads and (u32(p) == 0 or T0 <= u32(p) < T1):
            slots.append(u32(p)); p += 4
            if D0 <= u32(p) < D1 and u32(p + 4) >= 0xffff0000:
                slots += [0, 0]; p += 8
        while slots and not slots[-1]:
            slots.pop()
        more += len(slots) - x['nvirt']
        x['slots'] = slots
        x['virt'] = [hex(s) for s in slots if s in known]
        x['nvirt'] = len(slots)
json.dump(vt, open(vdst, 'w'))
print(len(heads), 'method tables,', more, 'slots past an empty one or in a second base')

names = {a: f['name'] for a, f in F.items()}
names.update({a: f'FUN_{a:08x}' for a in found})
taken = set(names.values())
for c, tabs in vt.items():                         # a found method is named Class_vN, as LabelVtables.java does
    for x in tabs:
        for i, s in enumerate(x['slots']):
            if s in found and names[s].startswith('FUN_') and f'{c}_v{i}' not in taken:
                names[s] = f'{c}_v{i}'
                taken.add(names[s])
ncall = collections.Counter(c for f in found.values() for c in set(f['calls']))
with open(dst, 'w', encoding='utf-8', newline='\n') as o:
    for a in sorted(names):
        f = F.get(a)
        if f:
            callees = list(f['callee_names'])
            if a < T1:
                for ins in md.disasm(img[a - base:a - base + f['size']], a):
                    if ins.mnemonic in ('call', 'push', 'mov') and ins.operands[-1].type == X86_OP_IMM:
                        t = ins.operands[-1].imm & 0xffffffff
                        if t in found and names[t] not in callees:
                            callees.append(names[t]); ncall[t] += 1
            row = [f['name'], f['size'], f['ncallers'] + (ncall[a] if a not in found else 0), ' | '.join(f['strings']), ','.join(callees)]
        else:
            g = found[a]
            row = [names[a], g['size'], ncall[a], ' | '.join(dict.fromkeys(g['strings'])),
                   ','.join(dict.fromkeys(names[c] for c in g['calls'] if c in names))]
        o.write(f'{a:08x}\t' + '\t'.join(map(str, row)) + '\n')
extra = [a for a in starts if a <= table[-1] and a not in in_table]
left = sum(1 for i, b in enumerate(used) if not b and img[T0 - base + i] not in b'\x90\xcc\x00')
print(len(F), 'functions before;', len(found), 'added,', sum(f['size'] for f in found.values()), 'bytes;',
      len(extra), 'in the index but not in the table (switch cases and the like);', left, 'bytes in neither')
