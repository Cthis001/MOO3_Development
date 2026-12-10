import re,sys
d=open(sys.argv[1],'rb').read()
out=open(sys.argv[2],'w',encoding='utf-8')
for m in re.finditer(rb'[\x20-\x7e]{5,}', d):
    out.write("%08x %s\n"%(m.start(), m.group().decode()))
