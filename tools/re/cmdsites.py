# Lists every place a tAICommand* order is built and the command type it gets.
# Usage: python cmdsites.py moo3.exe   (run from the workspace that holds out/vtables.json and out/functions.tsv)
import json,pefile,re,bisect,collections,sys
from capstone import *
pe=pefile.PE(sys.argv[1]); base=0x400000; d=pe.get_memory_mapped_image()
md=Cs(CS_ARCH_X86,CS_MODE_32)
r=json.load(open('out/vtables.json'))
funcs=[]
for line in open('out/functions.tsv',encoding='utf-8'):
    p=line.rstrip('\n').split('\t')
    if not re.match(r'^[0-9a-f]{8}$',p[0]) or len(p)<3 or not p[2].isdigit(): continue
    funcs.append((int(p[0],16),p[1],int(p[2]),p[4] if len(p)>4 else ''))
funcs.sort(); starts=[f[0] for f in funcs]
def fn_of(a):
    i=bisect.bisect_right(starts,a)-1
    return funcs[i] if i>=0 else None
res=collections.defaultdict(list)
for k in r:
    if not k.startswith('tAICommand') or k=='tAICommand': continue
    for v in r[k]:
        for ref in v['vt_refs']:
            a=int(ref,16)
            got=None
            for back in (2,3,6):
                ins0=next(md.disasm(d[a-base-back:a-base+8],a-back),None)
                if ins0 and ins0.address+ins0.size==a+4: got=back;break
            if got is None: continue
            code=d[a-base-got:a-base+0x180]
            for ins in md.disasm(code,a-got):
                m=re.match(r'dword ptr \[e[a-z]{2} \+ 0x18\], (0x[0-9a-f]+|\d+)$',ins.op_str)
                if ins.mnemonic=='mov' and m:
                    t=int(m.group(1),0)
                    if t<0x68:
                        f=fn_of(a); res[t].append((k,ref,f[1] if f else '?',(f[3] if f else '')[:160])); break
for t in sorted(res):
    seen=set()
    for k,ref,fn,s in res[t]:
        if fn in seen: continue
        seen.add(fn); print('%3d (0x%02x)\t%s\t%s\t%s\t%s'%(t,t,k,ref,fn,s))
