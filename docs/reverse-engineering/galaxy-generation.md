# Galaxy generation

How the original lays out a new galaxy, from Ghidra (`tGalaxyGenerator` and
`tStarMapGenerator`). The rewrite's port is `moo3_sim::galaxy`; star
systems are in [star-system-generation.md](star-system-generation.md).

## Order of work (`0x404780`, `tGalaxyGenerator::mCreate`)

1. Read the chosen shape and star-lane rows from `GalaxyConfigurations`
   (`0x409400` for presets, `0x40a490` for custom values).
2. Place the stars (`0x40bdd0`, `mGenerateSpiral`).
3. Sort them and find the map's bounds (`0x40e4f0`).
4. Choose black holes and neutron stars (`0x40ec40`, `mMakeSpecialSystems`).
5. Build each star: a `tBlackHole`, a `tNeutronStar`, or a normal system
   from the star generator (`0x406880`) with a 3-byte seed.
6. Star lanes (`0x40dca0`, `mPlaceLanesOn...`), then `0x40e880` and
   `0x410190`.
7. Nebulae (`0x40eec0`).
8. Place the empires and their homeworlds (`0x405260`), then the Guardian
   (`guardian.shp`).

Steps 6 to 8 are not ported yet.

## Settings

`0x409400` fills 15 integers from the shape row:

| Index | Source |
|---|---|
| 0 | `Num_Stars` 1: stars to aim for |
| 1, 2 | `Num_Stars` 2, 3: percent along arms, in the bulge |
| 3 | `100 - arms - bulge`: percent sprinkled |
| 4 to 9 | `Arm_Descript`: arms, segments, segment length, segment rotation, length increment, rotation decrement |
| 10, 11, 12 | `Distances` 2, 3, 1: bulge radius, sprinkle radius, max distance from an arm |
| 13 | `Specials` 2 |
| 14 | `Distances` 4: minimum star separation |

Angles index two 8192-entry float tables (cosine and sine) with
`angle & 0x1fff`, so a full circle is 8192 steps. (The sheet's own notes
say rotation is in 1/65536 of a circle; the code masks it to 13 bits.) The
rewrite computes the same table with integer maths (`moo3_core::trig`).

## Placing stars (`0x40bdd0`)

Up to three passes, each stopping early once the star count is reached.
Each pass does:

* **Bulge**: `total · bulge% / 100` tries. Angle `rng[0, 65536)`, radius
  `r = rng[0, bulge radius)`, position `r · (cos, sin)`; height
  `rng[0, R - r + 1) - (R - r) / 2`, so the bulge is thicker in the middle.
* **Arms**: arm `a` starts at angle `a · 8192 / arms` (the first arm at
  `8192 / arms`). From the centre, each segment moves the arm point by
  `length · (cos, sin)` of the current angle, then places
  `total · arm% / 100 / (segments · arms)` stars around it, each offset by
  `rng[0, 2M) - M` per axis (`M` = max distance from the arm) with height
  `rng[0, 15) - 7`. After the segment the angle grows by the rotation, the
  rotation shrinks by its decrement and the length grows by its increment.
* **Sprinkle**: `total · sprinkle% / 100` tries over the sprinkle disc,
  height `rng[0, 20) - 10`.

A star is kept (`0x40a9f0`) only if its distance in the plane to every
star already placed is at least the minimum separation. Every star also
adds two (bulge, sprinkle) or four (arm) "dust" points to a second list;
they are only drawn, never used by the rules, and the rewrite skips them.

## Ordering (`0x40e4f0`)

An insertion sort on the distance from the centre (`0x6d4790`), so star 0
is the one nearest the centre and ties keep their placing order. Star ids
follow this order.

## Black holes and neutron stars (`0x40ec40`, `0x6c8610`)

The counts come from `Specials.txt`, table `Galactic Specials`
(rows 2 `BlackHole` and 3 `NeutronStar`):

```
b     = rng[MaxNumber, MinNumber)
count = stars / b + D12Mod[rng[0, 12)]     (at least 0)
```

Black holes are at least 1. Stars are then drawn at random, skipping the
star nearest the centre and any star already special, until each count is
met. With the shipped numbers a 150-star galaxy gets 1 to 4 black holes
and 2 to 9 neutron stars.

## Still open

* Star lanes (`0x40dca0`), the two passes after it, nebulae and wormholes.
* `Galactic Specials Modifier` (fewer/more): where the game options apply
  it.
* A height clamp at the start of `0x40a9f0` (compares with -125) that
  never matters for the shipped shapes.
