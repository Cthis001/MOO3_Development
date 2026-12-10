import pefile,sys
from capstone import *
pe=pefile.PE(sys.argv[1]); base=pe.OPTIONAL_HEADER.ImageBase
va=int(sys.argv[2],16); n=int(sys.argv[3],16)
code=pe.get_data(va-base,n)
md=Cs(CS_ARCH_X86,CS_MODE_32)
for i in md.disasm(code,va): print("%08x  %-8s %s"%(i.address,i.mnemonic,i.op_str))
