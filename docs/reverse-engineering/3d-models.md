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

The turn is `Ry(third) * Rx(-first) * Rz(second)`. The hook's angles come
out turned round: `0x7b4960(4, 0, 5)` finds the display's three axes
left-handed and clears `+0x7c`, and then `0x7b4bd0` negates every angle it is
given. (Read without that until 2026-12-25, which showed another side of the
ship, brown where the original's is green, turning the wrong way. QA's two
pictures of the original's destroyer settle it.) Direct and ambient
light are both 0.6. The task force window (`0x4df490`) and MILITARY INFO (`0x57affa`)
have hooks that stand still, and the game writes its own figures over them when a ship
is picked: 40 degrees a second about the upright, angles -20, 0, 180, half a pixel a
voxel (`planet_screen::SHIP_POSE`). The shipyards' hook tilts the ship 20 degrees and
turns it 10 degrees a second. The colours are the model file's own palette;
there is no texture, glow or environment map. Two slips are kept, rows 70 and 71 in
[original-bugs.md](../original-bugs.md).

Layouts with the hook: the shipyards (new design and design pictures),
reserves, the planet's space forces panel and the task force screen. The
port shows the new design tab's, the space forces panel's and the task
force screen's (`View::models`). That is all of them: the exe never names
the reserves screen's layout, a screen the original dropped (plan 11.3).

## In the space battle

`0x5a9ca0` draws the ships and `0x5abac0` the debris through the same
code, with light and scale by the kind of object. Ported with plan 6.5:
the battle view draws the ships and fighters as models, at each
family's scale and four times that (`moo3-client/src/battle_view.rs`).
The debris is drawn since plan 9.15, and the Guardian and New Orions with
their own files (`combat-and-columns.md`, "How a ship goes").

# Orbital stations (`.QSM`)

Orbital designs are shown with textured triangle models, not voxels: 26
files in `Graphics.mob`, `Graphics/Space Combat/QSMs/`, their textures in
`Orbital Textures/` beside them. Read by `0x4f7950`, ported as
`moo3-data/src/qsm.rs` and `moo3-client/src/station.rs` (plan 9.14).

## The file

Big-endian, no header:

| What | Size |
|---|---|
| corners: `u16` count, then place, normal and texture place, 8 `f32` | 32 each |
| flat faces: `u16` count, then first corner and first triangle with their counts (not used by any screen) | 8 each |
| triangles: `u16` count, then the way it faces (3 `f32`), 3 corners (`u16`), texture (`u8`) | 19 each |
| textures: `u8` count, then a name ending in a zero and an `f32` | |

Texture 0 is the built-in `NoTexture`, so the file's first is 1. Most
files give a count far above the names they have (43 against 8) and go on
into memory rubbish; no triangle uses those. The human stations hold
normals that are not numbers. The port reads them as no direction, so such
a corner gets the least light.

## Which model (`0x523630`)

By the design's race family (`+0x68`) and model number (`+0x6c`, 1 to 7,
the hull's place in the size box halved, plus one, as the ships'):

| Number | Families 0 to 7 | New Orions (19) |
|---|---|---|
| 1, 2 | `Shp<Family>Doom` | `ShpOriSta2` |
| 3 | `Shp<Family>Sta1` | `ShpOriSta2` |
| 4, 5 | `Shp<Family>Sta1` | `ShpOriSta1` |
| 6, 7 | `Shp<Family>Sta2` | `ShpOriSta1` |

So the smallest stations, the starting Defense Base among them, get the
model called `Doom`.

## The turning station (`tQSMDisplay`, `0x4f6670`)

`0x5118f0` sets the same for every station: tilt 10.8 and turn 0.5 a
second, both in radians, 0.009 pixels a unit, light from the right
`(1, 0, 0)`. A corner goes to `Rx(tilt) * Rz(turn)`, flat (no
perspective), the larger depth the nearer. Its light is 0.99 times how far
it faces the light, and at least 0.55; 0.7 for the Ichthytosians' family
(4) and 0.8 for families 1, 5 and 7.

Used by the shipyards (`0x517720`, when the design's style is `Orbital`)
and the planet's space forces panel (`0x57af0f`, `OrbtQSMR`). There, the
line of all the stations shows the large icon instead
(`<Family>OrbitalIcon_LG`, `0x57b2d4`), and the line of system ships
`<Family>SysShip` (`0x588ed0`). The fish family's station icon is spelt
`IthOrbitalIcon`.
