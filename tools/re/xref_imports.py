import pefile,struct,sys,re,collections
pe=pefile.PE(sys.argv[1]); base=pe.OPTIONAL_HEADER.ImageBase
d=pe.get_memory_mapped_image()
text=[s for s in pe.sections if s.Name.startswith(b'.text')][0]
t0,t1=text.VirtualAddress,text.VirtualAddress+text.Misc_VirtualSize
want=sys.argv[2].split(',') if len(sys.argv)>2 else None
iat={}
for dll in pe.DIRECTORY_ENTRY_IMPORT:
    for imp in dll.imports:
        n=(imp.name or b'#%d'%imp.ordinal).decode()
        if want is None or dll.dll.decode().lower() in want: iat[imp.address]=dll.dll.decode()+'!'+n
def funcstart(rva):
    # walk back to nearest 55 89 e5 / 55 8b ec
    for r in range(rva, max(t0,rva-0x4000), -1):
        if d[r]==0x55 and d[r+1:r+3] in (b'\x89\xe5',b'\x8b\xec') and (d[r-1] in (0x00,0xc3,0xcc,0x90) or d[r-3]==0xc2): return r
    return None
funcs=collections.defaultdict(set)
for a,n in iat.items():
    for pat in (b'\xff\x15'+struct.pack('<I',a), b'\xff\x25'+struct.pack('<I',a)):
        for m in re.finditer(re.escape(pat), d[t0:t1]):
            r=t0+m.start(); f=funcstart(r)
            funcs[f].add(n.split('!')[1])
# strings referenced from each function: push imm32 / mov reg,imm32 into rdata/data
def strat(va):
    r=va-base
    if r<0 or r>=len(d): return None
    m=re.match(rb'[\x20-\x7e]{4,}', d[r:r+120])
    return m.group().decode() if m else None
for f in sorted(k for k in funcs if k):
    # find function end approx: next funcstart
    body=d[f:f+0x1500]
    end=len(body)
    for mm in re.finditer(rb'[\xc3\xc2][\x00\xcc\x90]*\x55(\x89\xe5|\x8b\xec)', body[3:]):
        end=mm.start()+4; break
    strs=[]
    for mm in re.finditer(rb'(?:\x68|[\xb8-\xbf])(....)', body[:end], re.S):
        s=strat(struct.unpack('<I',mm.group(1))[0])
        if s and s not in strs: strs.append(s)
    print("%08x size~%-5d %s | %s"%(f+base,end,sorted(funcs[f]),strs[:8]))
