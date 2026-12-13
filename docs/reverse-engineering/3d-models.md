# 3D models (`.vsx`)

First notes, for plan 6.5. Nothing here is ported yet.

## Where they are

`GameAssets/Common/Objects.mob` holds 27 `.vsx` files: one ship set per
race family at two sizes (`hum_all25.vsx`, `hum_all50.vsx` and so on),
the Guardian, the New Orions, and one debris set per family.
`0x5a8df0` loads a family's ship set and its debris (called with the
pairs from `sc1`: human 0, ethereal 1, geodesic 2, cybernetic 3,
ichthytoid 4, harvester 5, insectoid 6, saurian 7, Guardian 8, New
Orions 9). `0x660170` and `0x660070` read the whole file into one buffer;
the parsing happens where that buffer is used, which is not traced yet.
The drawing code at `0x75fc40` holds the errors "bad pos packing mode",
"bad color packing mode" and "bad normal packing mode", so vertices are
stored packed in more than one way.

## What the files show

* Offset 0: `cc 00 00 01`, then a big-endian `u32`: the file's size less
  its header.
* Offset 0x40: object names, 16 bytes each, zero padded (`DEBRIS0` to
  `DEBRIS3`; `FIT01`, `MIS01` to `MIS03`, `SHP01` to `SHP07`, `TRN01`
  in `hum_all25.vsx`).
* After the names, a block that starts `03 06 09 03`, then 8 bytes that
  differ by file, then big-endian counts. The debris file gives 8, 4, 4,
  16, 16 and the human ships file 8, 3, 12, 36, 36. 4 and 12 are the
  number of objects; 16 and 36 look like objects times a level count.
* In the debris files, a 256-entry palette (`00 RR GG BB`) follows that
  block, ending 0x514 bytes in, where the counted body starts.

The mesh data after the header is not decoded.
