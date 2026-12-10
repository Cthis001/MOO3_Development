# Find 8-character ASCII tags built from pairs of 32-bit immediates in moo3.exe code,
# and join them with the spreadsheet table names, column headings and row Type_IDs.
# Usage: python tagscan.py moo3.exe Spreadsheets.mob out/functions.tsv out/tag_usage.tsv
import sys,re,zipfile,bisect,collections,pefile,struct
from capstone import *
exe,mob,ftsv,outp=sys.argv[1:5]
pe=pefile.PE(exe); base=0x400000; d=pe.get_memory_mapped_image()
md=Cs(CS_ARCH_X86,CS_MODE_32); md.detail=True
funcs=[]
for line in open(ftsv,encoding='utf-8'):
    p=line.rstrip('\n').split('\t')
    if len(p)<3 or not re.match(r'^[0-9a-f]{8}$',p[0]) or not p[2].isdigit(): continue
    funcs.append((int(p[0],16),p[1],int(p[2])))
funcs.sort()
ok=re.compile(r'^[A-Za-z0-9_ %]{4}$')
def asc(v):
    s=struct.pack('<I',v).decode('latin1')
    return s if ok.match(s) else None
# spreadsheet vocabulary
vocab=collections.defaultdict(set)
z=zipfile.ZipFile(mob)
for n in z.namelist():
    if not n.lower().endswith('.txt'): continue
    t=z.read(n).decode('latin1'); table=None
    for line in t.splitlines():
        c=line.split('\t')
        if c[0]=='TableStart': table=(c[1] if len(c)>1 and c[1] else (c[2] if len(c)>2 else '?')).strip()
        elif c[0]=='ColumnHeadingsStart':
            for h in c[1:]:
                h=h.strip()
                if h: vocab[h[:8]].add('col %s/%s'%(n.split('/')[-1][:-4],table))
        elif table and c[0].strip() and c[0] not in ('TableEnd','RowHeadingsStart'):
            vocab[c[0].strip()[:8]].add('row %s/%s'%(n.split('/')[-1][:-4],table))
uses=collections.defaultdict(set)
for start,name,size in funcs:
    if size>200000: continue
    imms=[]
    for ins in md.disasm(d[start-base:start-base+size+16],start):
        if ins.address>=start+size: break
        for op in ins.operands:
            if op.type==CS_OP_IMM:
                a=asc(op.imm & 0xffffffff)
                if a: imms.append((ins.address,a))
    for (a1,s1),(a2,s2) in zip(imms,imms[1:]):
        if a2-a1<=16:
            for tag in (s1+s2,s2+s1):
                if tag in vocab or tag.rstrip() in vocab:
                    uses[tag].add('%s@%x'%(name,start))
with open(outp,'w',encoding='utf-8') as f:
    for tag in sorted(uses):
        f.write('%s\t%s\t%s\n'%(tag,'; '.join(sorted(vocab.get(tag) or vocab.get(tag.rstrip()))),' '.join(sorted(uses[tag]))))
print(len(vocab),'spreadsheet names;',len(uses),'used in code')
