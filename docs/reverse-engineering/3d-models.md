# 3D models (`.vsx`)

Decoded in pass 201. `moo3_data::model` reads the files and
`moo3_client::model` draws them; both follow the original's drawing code,
`0x75fc40`.

A model is not made of triangles. It is a shell of small coloured cubes
(voxels), each with the direction its surface faces, drawn as little
squares with a depth test.

## Where they are

`GameAssets/Common/Objects.mob` holds 27 `.vsx` files: one ship set per
race family at two sizes (`hum_all25.vsx`, `hum_all50.vsx` and so on),
the Guardian, the New Orions, and one debris set per family.

* `0x5a8df0` loads a family's ship set and its debris for the space
  battle (called with the pairs from `sc1`: human 0, ethereal 1, geodesic
  2, cybernetic 3, ichthytoid 4, harvester 5, insectoid 6, saurian 7,
  Guardian 8, New Orions 9). The battle uses the `25` files.
* `0x4dff20` names a family's file for a ship picture, `50` or `25`
  (`model::ships_file`). The family is the race table's species number.
* `0x4d5db0` picks the object for the ship size box: `shp0` and
  `index / 2 + 1`, so `shp01` to `shp07` (`model::ship_object`).
* The objects of a ship set: `FIT01` (fighter), `MIS01` to `MIS03`
  (missiles), `SHP01` to `SHP07`, `TRN01` (transport). A debris set has
  `DEBRIS0` to `DEBRIS3`. The code asks for them in lower case.

## The container

Numbers are big-endian. `0x79e180` opens a file and swaps its numbers in
place, guided by flags in the directory.

| Offset | What |
|---|---|
| 0 | `cc 00 00 01` |
| 4 | where the directory is (it ends the file) |
| 0x40 | the first chunk |

The directory is a count, then 24 bytes a chunk: a four-letter tag, a
number, the chunk's offset and size, and two more values (the second is
the byte-swap flags). `0x79e310` finds a chunk by tag and number.

| Tag | What |
|---|---|
| `CKHD` | header and palette, one a file |
| `CKNM` | an object's name, 16 bytes |
| `CKSQ` | a sequence: one object at one level of detail |
| `CKFR` | a frame |
| `CKMT` | every frame's packed blocks, one a file |
| `CKFV` | which blocks of a frame show from each side |

`CKHD`: `+0` `03 06 09 03` (a later version, `03 06 09 06`, packs its
blocks tighter; the code knows it but no shipped file uses it), `+0x10`
palette size (256), `+0x18` levels of detail, `+0x1c` objects, `+0x20`
sequences, `+0x24` frames, `+0xa8` the palette, `00 RR GG BB` each.

`CKSQ`, number `level * objects + object`: `+0` scale (`f32`: 1, 1/2,
1/4, 1/8), `+0x10` how long it runs, `+0x14` first frame, `+0x18` frame
count. Every shipped sequence has one frame, so nothing moves by itself.

`CKFR`: `+0` scale, `+4` and `+0x10` the box's low and high corners (the
high one is just outside), `+0x1c` the pivot the object turns about,
`+0x38` block count, `+0x3c` each block's offset in `CKMT`, -1 for none.

`CKFV`: a byte count of directions (3: six sides of 8 by 8), then 8
bytes in, a bit per block for each direction. It lets the original skip
blocks facing away. The port does not read it: the depth test gives the
same picture.

## Blocks

A block is a cube of four voxels a side. Its first byte says how it is
packed, the next three are its corner. Then:

1. **Places** (bit 3 of the first byte). 0: the low three bits count
   them, a byte each. 1: a 64-bit mask, the first place in the highest
   bit. A place is `x * 16 + y * 4 + z`.
2. **Colours** (the top two bits). 0: a byte each. 1: one byte for all.
   2: a base byte, then four bits each, high half first, added to it.
3. **Directions** (bits 4 and 5). A byte that picks a table of
   directions (0 in every shipped block), then packed as the colours are.

The blocks of all 27 files follow one another with no gap, which is how
the reading was checked. The install test unpacks every object.

## Directions and light

`0x75e330` builds the 256 directions: the low four bits step around the z
axis, the high four from bottom to top, each at the middle of its step.

`0x75ecd0` works out a light level per direction:
`31 * (direct * max(0, direction . light) + ambient)`, at most 63. A
level of 32 shows the palette's colour; below it the colour darkens, and
above it goes toward white, `255 - (255 - colour) * (63 - level) / 32`.

## Level of detail and size

`0x75f3a0` starts at the coarsest level and takes finer ones until a
voxel is at most 0.707 pixels, or the finest is reached. A voxel is then
drawn 1 pixel wide up to 0.7, 2 up to 1.4, 3 up to 2.1, and 4 above
(`0x75fc40`). The larger depth is the nearer.

Small models are drawn 1.5 or 2 times too large and shrunk, which smooths
their edges. The port draws everything at twice the window's own pixels
and averages.

## The turning ship in a screen (`tVoxelDisplay`, `0x716340`)

A layout rect with a `VOXLDISP` hook shows a model. After the three ids:

| Field | Object | What |
|---|---|---|
| file, object | `+0x20`, `+0x2c` | stand-ins; the game sets its own |
| three `f32` | `+0x30` | degrees a second about each axis |
| three `f32` | `+0x3c` | the angles |
| `f32` | `+0x48` | pixels a voxel, when not fitted |
| `f32` | `+0x4c` | fit: the box's diagonal against the rect's shorter side |
| three `f32` | `+0x50` | toward the light |
| `u8` | `+0x5c` | bit 1: fit the model to the rect |

The turn is `Ry(-third) * Rx(first) * Rz(-second)`. Direct and ambient
light are both 0.6. The shipyards' hook tilts the ship 20 degrees and
turns it 10 degrees a second. Two slips are kept, rows 70 and 71 in
[original-bugs.md](../original-bugs.md).

Layouts with the hook: the shipyards (new design and design pictures),
reserves, the planet's space forces panel and the task force screen. The
port shows the new design tab's so far (`View::models`, and `View::bases` for
the orbital bases below).

## The orbital bases (`.QSM`, `tQSMDisplay`)

An orbital base is not a voxel model but a mesh of textured triangles, in
`Graphics.mob` under `Graphics/Space Combat/QSMs/`, its pictures in `Orbital
Textures/` beside it (26 models). For a design of the class Orbital the
shipyards empty the `VOXLDISP` rect (`0x517670`) and show the mesh in the
`QSMDISPL` rect inside it (`SDQSMDis`, `0x517720`, `0x5118f0`).

**Which** (`0x523630`): by the owner's family and the hull's `UseGraph`
(`TechTables.txt`, 1 to 7, the number the ships' `shp0N` go by). 1 and 2 are
`Shp<Race>Doom`, 3 to 5 `Shp<Race>Sta1`, 6 and 7 `Shp<Race>Sta2`; the New
Orions have `ShpOriSta2` up to 3, then `ShpOriSta1`. A Battle Cruiser hull is
3, so its base is `Sta1`.

**The file** (big-endian):

| What | Size |
|---|---|
| vertices, `u16` count | 32 each: place, direction (3 `f32` each), texture place (2 `f32`) |
| strips, `u16` count | 8 each, not needed to draw |
| faces, `u16` count | 19 each: direction (3 `f32`), 3 corners (`u16`), texture (`u8`, from 1; 0 none) |
| textures, `u8` count | each a name ending in NUL, then an `f32` |

Some files list more textures than their faces use and end in rubbish, and a
few have directions that are not numbers, which get the least light. Texture
places run past 1 and repeat.

**Drawing** (`0x4f6670`, `0x4f8440`): the mesh turns about its own `z` by 0.5
radians a second, is tipped by 10.8 radians about `x`, and is drawn at 0.009
pixels a unit from the rect's middle. The light comes from the picture's right
(+x): 0.99 of it, and no less than 0.55 (0.7 for family 4; 0.8 for 1, 5 and
7), smooth between corners. What the drawing flag `0x44` of `0x778d10` does is
not known; that the larger depth is the nearer is taken from the voxel models
and looks right. The port is `moo3-data/src/mesh.rs` and
`moo3-client/src/base_model.rs`, in SHIP DESIGN only; the battles do not draw
them yet (plan 9.14).

## In the space battle

`0x5a9ca0` draws the ships and `0x5abac0` the debris through the same
code, with light and scale by the kind of object. Ported with plan 6.5:
the battle view draws the ships and fighters as models, at each
family's scale and four times that (`moo3-client/src/battle_view.rs`).
The debris is drawn since plan 9.15, and the Guardian and New Orions with
their own files (`combat-and-columns.md`, "How a ship goes").
