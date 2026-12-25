#!/usr/bin/env python3
"""Where the functions coverage.py could not class link up (plan 9.42, U-17).

For each `unknown` row of coverage.py's TSV: climb from the function to the
code that reaches it, by calls and by function pointers taken in code or kept
in data (callbacks, vtables, tables of handlers), up to the first classed
function on every path. Where nothing reaches it, the nearest classed
functions on each side give the source file it was compiled in.

  python tools/re/link_functions.py --tsv function_coverage_now.tsv \
      --asm all.asm --exe moo3.exe --out links.tsv

`all.asm` is the whole program's listing (`address<TAB>instruction`, one a
line). Nothing here needs the game's data files.
"""
import argparse
import bisect
import collections
import csv
import re
import struct

IMAGE_SHIFT = 0x401C00  # address - file offset, in the exe's data section
# What only code that knows the game's state calls or reads.
STATE = {
    0x6B4230: 'empire', 0x6D2880: 'star', 0x6921C0: 'planet', 0x692190: 'planet',
    0x5B36A0: 'relation', 0x5C0C40: 'senate', 0x6F67B0: 'dice',
}
GAME = 0x9D8D94  # the game object


def main():
    ap = argparse.ArgumentParser()
    for n in ('tsv', 'asm', 'exe', 'out'):
        ap.add_argument('--' + n, required=True)
    a = ap.parse_args()

    csv.field_size_limit(1 << 30)
    rows = {}
    for r in csv.DictReader(open(a.tsv, encoding='utf-8'), delimiter='\t', quoting=csv.QUOTE_NONE):
        rows[int(r['addr'], 16)] = r
    starts = sorted(rows)
    size = {s: int(rows[s]['size']) for s in starts}

    def containing(ad):
        i = bisect.bisect_right(starts, ad) - 1
        return starts[i] if i >= 0 and ad < starts[i] + max(size[starts[i]], 1) else None

    up = collections.defaultdict(dict)  # function -> {who reaches it: how}
    state = collections.defaultdict(set)
    data_users = collections.defaultdict(set)  # data address -> functions that read it
    lo, hi = starts[0], starts[-1]
    hexa = re.compile(r'0x([0-9a-f]{6,8})\b')
    for line in open(a.asm, encoding='utf-8', errors='replace'):
        ad, _, ins = line.rstrip('\n').partition('\t')
        if '0x' not in ins:
            continue
        for h in hexa.findall(ins):
            t = int(h, 16)
            if t < lo or t > 0xA00000:
                continue
            f = containing(int(ad, 16))
            if f is None:
                # Code between two functions belongs to the one before it:
                # a part its table of cases reaches.
                f = starts[max(bisect.bisect_right(starts, int(ad, 16)) - 1, 0)]
            if t == GAME:
                state[f].add('game')
            if t in STATE:
                state[f].add(STATE[t])
            if t in rows and t != f:
                up[t][f] = 'call' if ins.startswith(('CALL', 'J')) else 'pointer'
            elif t > hi:
                data_users[t].add(f)

    # Function pointers kept in data: a table is reached by whoever reads
    # the nearest address at or before it.
    raw = open(a.exe, 'rb').read()
    used = sorted(data_users)
    for off in range((hi + 0x1000 - IMAGE_SHIFT) & ~3, len(raw) - 3, 4):
        t = struct.unpack_from('<I', raw, off)[0]
        if t in rows and rows[t]['kind'] == 'unknown':
            at = off + IMAGE_SHIFT
            i = bisect.bisect_right(used, at) - 1
            if i >= 0 and at - used[i] < 0x400:
                for f in data_users[used[i]]:
                    if f != t:
                        up[t].setdefault(f, 'table')

    def area(s):
        r = rows[s]
        return r['subsystem'] or {'third-party': 'Library', 'engine': 'Engine',
                                  'save-load': 'Save and network'}.get(r['kind'], r['kind'])

    out = []
    for s in starts:
        if rows[s]['kind'] != 'unknown':
            continue
        seen, edge, hits, first = {s}, [s], collections.Counter(), None
        how = ''
        while edge and not hits:
            nxt = []
            for x in edge:
                for u, h in up[x].items():
                    how = how or h
                    if u in seen:
                        continue
                    seen.add(u)
                    if rows[u]['kind'] == 'unknown':
                        nxt.append(u)
                    else:
                        hits[area(u)] += 1
                        first = first or u
            edge = nxt
        if not hits:
            how = 'beside' if not up[s] else 'beside, through ' + how
            i = starts.index(s)
            for step in (-1, 1):
                j = i + step
                while 0 <= j < len(starts) and rows[starts[j]]['kind'] == 'unknown':
                    j += step
                if 0 <= j < len(starts):
                    hits[area(starts[j])] += 1
                    first = first or starts[j]
        out.append((s, size[s], how, hits.most_common(), first, sorted(state[s])))

    with open(a.out, 'w', encoding='utf-8', newline='\n') as o:
        o.write('addr\tsize\tlinked\tareas\tvia\tstate\n')
        for s, z, how, hits, first, st in out:
            o.write('0x%06x\t%d\t%s\t%s\t%s\t%s\n' % (
                s, z, how, ', '.join('%s %d' % h for h in hits[:4]),
                rows[first]['label'].replace('FUN_00', '0x') if first else '', ' '.join(st)))
    n = collections.Counter((h[2].split(',')[0], h[3][0][0] if len(h[3]) == 1 else 'shared') for h in out)
    for k, v in sorted(n.items(), key=lambda x: -x[1]):
        print(v, *k)


if __name__ == '__main__':
    main()
