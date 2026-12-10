import pefile, sys, collections
pe = pefile.PE(sys.argv[1])
print("ImageBase %08x  Entry %08x  TimeDateStamp %d" % (pe.OPTIONAL_HEADER.ImageBase, pe.OPTIONAL_HEADER.AddressOfEntryPoint, pe.FILE_HEADER.TimeDateStamp))
import datetime; print(datetime.datetime.utcfromtimestamp(pe.FILE_HEADER.TimeDateStamp))
print("Linker", pe.OPTIONAL_HEADER.MajorLinkerVersion, pe.OPTIONAL_HEADER.MinorLinkerVersion)
for s in pe.sections:
    print("%-8s va=%08x vsz=%08x raw=%08x rsz=%08x chr=%08x ent=%.2f" % (s.Name.rstrip(b'\0').decode(errors='replace'), s.VirtualAddress, s.Misc_VirtualSize, s.PointerToRawData, s.SizeOfRawData, s.Characteristics, s.get_entropy()))
for d in pe.DIRECTORY_ENTRY_IMPORT:
    print(d.dll.decode(), len(d.imports), [ (i.name or b'#%d'%i.ordinal).decode() for i in d.imports][:80])
