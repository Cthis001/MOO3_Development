import pefile,struct,sys
pe=pefile.PE(sys.argv[1]); base=pe.OPTIONAL_HEADER.ImageBase; d=pe.get_memory_mapped_image()
def scan(v):
    b=struct.pack('<I',v); out=[]; i=d.find(b)
    while i!=-1: out.append(i+base); i=d.find(b,i+1)
    return out
for a in sys.argv[2:]:
    v=int(a,16); hits=scan(v); print(a, [hex(h) for h in hits])
    for h in hits[:3]:
        print('   context', hex(h), struct.unpack('<8I', d[h-base-8:h-base+24]))
