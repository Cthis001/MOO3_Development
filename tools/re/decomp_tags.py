# Make Ghidra decompiler output easier to read: show 32-bit immediates that are 4 ASCII chars as text
# (the game builds its 8-character tags from two of them) and drop declaration and no-op lines.
# Usage: python decomp_tags.py out/decomp_x.c > out/x_annot.c
# Replace 32-bit hex immediates that are 4 printable ASCII chars with 'xxxx' text, and drop noise lines.
import sys,re,struct
ok=re.compile(r'^[A-Za-z0-9_ %]{4}$')
def rep(m):
    v=int(m.group(0),16)
    if v<0x20202020 or v>0x7a7a7a7a: return m.group(0)
    s=struct.pack('<I',v).decode('latin1')
    return "'%s'"%s if ok.match(s) else m.group(0)
for line in open(sys.argv[1],encoding='utf-8',errors='replace'):
    if not line.strip() or 'FUN_006f3b00();' in line: continue
    if re.match(r'^\s+(undefined|int|uint|char|bool|byte|short|code|longlong|float10|ulonglong)\d* \*?\w+( \[\d+\])?;$',line): continue
    print(re.sub(r'0x[0-9a-f]{8}',rep,line),end='')
