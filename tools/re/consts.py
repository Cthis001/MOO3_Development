import pefile,struct,sys
pe=pefile.PE(sys.argv[1]); base=pe.OPTIONAL_HEADER.ImageBase
d=open(sys.argv[1],'rb').read()
def find(label,b):
    hits=[]; i=d.find(b)
    while i!=-1 and len(hits)<20:
        hits.append(hex(pe.get_rva_from_offset(i)+base)); i=d.find(b,i+1)
    print(label,hits)
for v in (30269,30307,30323,171,172,170):
    find('i32 %d'%v, struct.pack('<i',v))
for v in (30269.0,30307.0,30323.0):
    find('f64 %r'%v, struct.pack('<d',v)); find('f32 %r'%v, struct.pack('<f',v))
