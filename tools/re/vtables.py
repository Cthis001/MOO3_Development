# Map class-name strings -> vtables (CodeWarrior layout: [name*, 0, fn, fn, ...]) and constructors.
import pefile,struct,sys,re,json
pe=pefile.PE(sys.argv[1]); base=pe.OPTIONAL_HEADER.ImageBase; d=pe.get_memory_mapped_image()
T0,T1=base+0x1000, base+0x1000+0x3faa00
def u32(va): return struct.unpack('<I', d[va-base:va-base+4])[0]
names={}
for m in re.finditer(rb'\x00\??(t[A-Z][A-Za-z0-9_]{2,60})\x00', d[0x3fc000:0x557000]):
    names[0x3fc000+m.start(1)+base]=m.group(1).decode()
res={}
def ptrs_to(v):
    b=struct.pack('<I',v); out=[]; i=d.find(b)
    while i!=-1:
        if i%4==0: out.append(i+base)
        i=d.find(b,i+1)
    return out
for sva,name in names.items():
  for ti in ptrs_to(sva):
    b=struct.pack('<I',ti); i=d.find(b)
    while i!=-1:
        va=i+base
        if i%4==0 and u32(va+4)==0 and T0<=u32(va+8)<T1:
            fns=[]; p=va+8
            while T0<=u32(p)<T1: fns.append(u32(p)); p+=4
            # constructors: code that stores vtable address (va or va+8)
            ctors=set()
            for tgt in (va, va+8):
                pb=struct.pack('<I',tgt); j=d.find(pb, 0x1000, 0x3fca00)
                while j!=-1:
                    ctors.add(j+base); j=d.find(pb,j+1,0x3fca00)
            res.setdefault(name,[]).append({'vtable':hex(va),'nvirt':len(fns),'virt':[hex(f) for f in fns],'vt_refs':sorted(hex(c) for c in ctors)})
        i=d.find(b,i+1)
json.dump(res, open(sys.argv[2],'w'), indent=1)
print(len(names),'names', len(res),'with vtables')
