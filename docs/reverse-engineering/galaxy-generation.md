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
8. Every planet's specials (`0x6c8240`, [planet-specials.md](planet-specials.md)),
   then the empires and their homeworlds (`0x405260`), then the Guardian
   (`guardian.shp`).

Steps 1 to 7 are ported (step 5 runs last in the port, with its own
random streams). Step 8 is ported: the choice of starting stars and
moving each empire's best system there (2026-12-18). The Guardian is not
yet.

## The computer players' races (`0x6c9410`)

The people's empires are made first, each from its player's choices
(`0x4aab60`), then the computers', one after another (`0x4c62d0`, seats 32 - n
to 31, asking `0x4adaf0` for race `0xff`). For those `0x6c9410` draws one:

1. It counts how many empires each species and each race has so far. People
   count (`0x6cb230`, `0x6cb250`), with the race they chose even when
   customised, and so does every computer already made. The counts are cleared
   for each new game (`0x6cba50`).
2. Only species 0 to 7 are looked at (`0x92dea0` is 8): the race list's, the
   Ithkul among them. The New Orions (species 19) are given their race by
   number, and natives' species never come up.
3. It keeps the species with the lowest count: those with none, else those
   with one, with two, with three.
4. Every race of those species goes in the draw once (up to three a species,
   `0x92dea4`), unless two empires have it already; three when all species have
   three. A species with no second race has its first put in again whatever its
   count, so the Silicoids and the Ithkul weigh 2, as a species of two races
   does, and the Humans' and the Sakkra's families 3.
5. One is drawn with the game's shared generator (`0x420760`), which every
   machine of a network game has in the same state. With an empty draw the race
   is 0, Human; 16 computers never get there.

So two computers can share a race, and one can have the player's, but no
species comes twice before all eight have come. Nothing on the setup screens
fixes a computer's race; only a debug start (`0x97a0e4` = 0x14) names them.

The original's saves agree. Species by seat, the people first:

| Game | People | Computers |
|---|---|---|
| Human, turn 1 | 0 | 1 7 5 3 2 4 6, then 7 |
| Human, long game | 0 | 7 5 1 4 3 2 6, then 2 |
| Klackon, turn 200 | 6 | 0 1 4 2 3 5 7, then 0 |
| LAN, two Humans | 0 0 | 2 5 3 4 7 6 1, then 3 |

**Ported** as `start::computer_races`, from a stream of the game's seed. The
machine that sets the game up draws; the start message and saves hold the races.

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

Angles index two 8192-entry float tables (sine, `0x9d95c4`, and cosine, `0x9db5c4`: the filler `0x744ce0`
stores FSIN in the first) with
`angle & 0x1fff`, so a full circle is 8192 steps. (The sheet's own notes
say rotation is in 1/65536 of a circle; the code masks it to 13 bits.) The
rewrite computes the same table with integer maths (`moo3_core::trig`).

## Placing stars (`0x40bdd0`)

Up to three passes, each stopping early once the star count is reached.
Each pass does:

* **Bulge**: `total · bulge% / 100` tries. Angle `rng[0, 65536)`, radius
  `r = rng[0, bulge radius)`, position `r · (sin, cos)`; height
  `rng[0, R - r + 1) - (R - r) / 2`, so the bulge is thicker in the middle.
* **Arms**: arm `a` starts at angle `a · 8192 / arms` (the first arm at
  `8192 / arms`). From the centre, each segment moves the arm point by
  `length · (sin, cos)` of the current angle, then places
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
count = up(stars / b + D12Mod[rng[0, 12)])     (at least 0)
```

The sum is fixed point, and `up` is `0x6f3bb0`: cut toward zero, then one
more when there is any fraction. So 50 stars at 60 to a special give 1, and
still 1 with a modifier of -1 (-0.17 is cut to 0, then the one is added).
Until network protocol 91 the port cut the division instead, which made
about one black hole, one neutron star and one wormhole too few in most
galaxies; games begun then keep the galaxy they had
(`PastRules::cuts_star_specials`).

Black holes are at least 1. Stars are then drawn at random, skipping the
star nearest the centre and any star already special, until each count is
met. With the shipped numbers a 150-star galaxy gets 1 to 5 black holes
and 2 to 10 neutron stars (Average specials).

## The specials setting (`0x6c7060`)

START NEW GAME's specials list (`NGSPE`: Fewer, Average, More; kept at
`0x9c7119`, Fewer by default) is applied when `Specials.txt` is read:

* `Galactic Specials Modifier`: the `FewerMod` (1.5) or `MoreMod` (0.75)
  row's first value, 1 for Average, multiplies every `Galactic Specials`
  row's `MinNumber` and `MaxNumber` (whole number times fixed point,
  `0x6f47f0`, then truncated, `0x6f3b30`). The counts above divide the
  star count by these, so Fewer gives fewer black holes, neutron stars,
  wormholes and nebulae.
* `Regional Specials Modifiers` (`FewerMod` 0.5, `MoreMod` 1.33, 1 for
  Average) multiplies each `Region Specials Chance` cell, rounded
  (`0x6f3b50`).
* `Planetary Specials Modifiers`: the first or second value (0 for
  Average) is kept at `0x95fff0`.

The port applies all three: the first through
`GalacticSpecials::for_setting`, from the game settings' `specials`, and
the regional and planetary ones through `specials::SpecialRules` (see
[planet-specials.md](planet-specials.md)).

## Star lanes (`0x40dca0`)

Settings come from the star-lane row (`H` to `N`), filled by `0x409400`
into a second block: max lanes per star, max lane distance, nearest `n`
stars (`Chance_Descript` 4), die size, base chance, deduction per lane,
minimum lane separation (`Distances` 5). Black holes and neutron stars
never get lanes.

Lanes grow outward from the star nearest the centre, round by round:

1. For each star reached last round that has fewer lanes than the
   maximum: list the stars closer than the max distance (`0x40b890`; the
   distance includes height), nearest first, and try the first `n`. For
   each try, while the star is below the maximum: skip special or full
   targets; the chance is `base - max(lanes(s), lanes(t)) · deduction`;
   if positive, roll `rng[0, die)` and continue only if under it; skip if
   the two are already linked or the lane fails the check below;
   otherwise make the lane and put the target in next round's list.
2. If next round's list is not empty, restore the preset's settings and
   go on with it.
3. Otherwise (at most 200 times): every normal star with no lanes looks
   at the stars within reach; while nothing has been linked this pass,
   for each non-special one it rolls `rng[0, 5)` and links to it if the
   roll is under 2, the target already has a lane and the check passes
   (the target's lane count is not limited here). Linked stars start the
   next round. If no star is left without lanes, stop. If nothing was
   linked, the reach grows by 15. If no star has any lane yet, the
   nearest-`n` grows by 1, the reach by 5 and the centre star tries
   again.

**Lane check** (`0x40ab60`): the new lane may not cross (`0x745170`) any
lane made by another star, may not pass through the square of half-size
"minimum lane separation" around any other star (tested along the
square's diagonals), and may not pass near a black hole (half-size from
the shape row's second `Specials` value, 4 in the shipped data). Two quirks are kept: lanes are skipped
by their slot number instead of their target, and two segments sharing an
end count as crossing when their bounding boxes overlap.

**Crossing test** (`0x745170`): the bounding boxes must overlap strictly;
then the lines' meeting point (from slopes in fixed point, with vertical
and horizontal cases handled and parallel lines meeting at x = 0) must lie
inside both boxes.

## Lane levels and wormholes (`0x40e880`)

If the game's varied-lanes setting is on (a global compared with 2), each
lane gets a level `rng[0, 5)`, walking the stars in order and each star's
own lanes in order; otherwise every level is 0.

Wormholes: the count is `up(stars / b + d12[roll])` from the `Wormholes` row
(the same rule as black holes, `0x6c8610`). Up to one try per star while
holes remain: pick a random star; skip it unless it is a normal star; list
every other star farther than the shape row's first `Specials` value (100)
in 3D (`0x40bba0`); pick one at random, or, from that random start, the
first candidate without a wormhole yet (if all have one, the last one
looked at); skip unless the target is a normal star. The hole gets a flag
set when `rng[0, 100) < 100 - %Chance` and a value `rng[4, 11)`
(`0x6dd500`, stored as a byte). It is not the trip's length: a wormhole's
travel cost is always 1 (see [`ships-and-task-forces.md`](ships-and-task-forces.md)).

## Off-road links (`0x410190`)

From the shape row's `OffRoad_Lanes` (short, medium and long range, each
with a per-star maximum). Three passes, each comparing a star's links when
the pass reaches it with the pass's maximum, never linking a black hole or
neutron star or a pair already linked:

1. each star, its neighbours within the short range, nearest first;
2. each star, its neighbours within the medium range, farthest first;
3. each star farther than the long range from the centre star, its
   neighbours within the long range, farthest first, each with a `rng[0,
   3) == 0` chance.

Pass 2 builds each link with the previous pass's loop counter (the star
count) as its start, a bug; the port records the right star.

## Nebulae (`0x40eec0`)

`k = stars / 20`; the count is `rng[max(k/2, 1), k + 1)`. Each nebula
rolls a 16-bit number (`rng[0, 65536)`, the seed of its map picture), then picks
a star: random stars until `rng[0, 500 - round(distance from centre)) <
30`, so stars near the rim are likelier. The star records the nebula
(a later nebula on the same star replaces the earlier in the original).
`NebulaEffects` in the star sheet holds the effect (`mPopGrow*=0.9`). The
generator reads the table into each nebula's record (`0x418880`; the
records at `0x9572b8`, `0x14` bytes each, found by `0x403920`). The star
keeps the nebula's number at `+0x20` (-1 for none). That is all it does
(5.10): see "What a nebula does" below.

### What a nebula does (5.10, rechecked 2026-12-18)

On the galaxy map it is drawn as a cloud; in the game's rules it does
nothing. The 2026-12-18 recheck read every reader of the nebula records
(`0x9572b0` list, count `0x9572b4`, records `0x9572b8`, finder
`0x403920`, count `0x403980`) and scanned every instruction that reads a
byte at `+0x20` (the star's nebula number) with a signed test. The only
readers are the generator (`0x40eec0`), the save and load of the galaxy
section (`0x403b10` writes each record with `0x6077d0`, `0x403be0` reads
it with `0x6078b0`), the map (below) and star slot 67.

**The rules: nothing.** Each turn the star's slot 67 (`0x6d7b20`) builds
a list on the stack. It holds the nebula's modifiers, each a
`tModifierTag` under the source key `  Nebula`, and then each empire's
system at the star appends its own list to it (`tSystemImp` slot 109,
`0x6da430` -> `0x4184e0`, from system `+0x50`). The star then runs its
planets' slot `0x5cc` (`0x699f10`, the planets' specials, which takes
no list) and destroys the list (`0x41ad10`); the disassembly confirms
that the list's address goes nowhere else. The key `  Nebula`
(`0x654e2020`, `0x616c7562`) appears in no other code. So the shipped
`mPopGrow*=0.9` never slows growth
([`original-bugs.md`](../original-bugs.md), 85). Space combat never
reads a nebula: the battle setup (`0x46b480`, `0x46bf70`, `0x46b050`),
the combat ship builder (`0x520260`, `0x520e80`) and the shield
(`0x53f3c3`) take shields only from the ship's design, and no combat
picture or text names a nebula. Movement, supply, scanning and the AI
do not read one either. The manual's only claim is the map's `N` key;
"no shields in a nebula" is a rule of the first two games, not of this
one (cthis checked in play too). The port keeps this: a nebula changes
nothing (`nebulae_change_nothing`, `tests/systems.rs`).

**Where a star's nebula lives.** The record keeps its number at `+0`,
its star at `+1`, its effects at `+4` and its roll at `+0x10`; the star
keeps the number at `+0x20` (-1 for none). The home system swap moves
the star object, and with it that byte, but not the record, so a swapped
home star can name a nebula that is drawn at the star it came from (one
in `AutoSave_00001`). Only the record's star counts for the drawing, so
the port keeps nebulae with the place. `moo3_sim::original::galaxy`
imports the records (`the_map_comes_from_the_save`).

**The map** (`0x566fd0`, the map's setup, and `tUIMapDisplay_v13`,
`0x5688c0`, its drawing; `moo3_client::nebula`):

* `0x565150` loads `Graphics/Junk/TestNebula1.png` to `TestNebula12.png`
  (256 by 256, purple on black) into the map's `+0x6c`.
* For each nebula, `0x565b20` makes 4 puffs (`0x905250`) of size 8
  (`0x905254`) at its star. Its random numbers are the original's
  generator (`0x6f67b0`) seeded with the roll's bytes: `roll >> 8`,
  `(roll & 0xff0) >> 4`, `(roll & 0xff) >> 4`, each 0 taken as 1 (the
  roll's lowest four bits are never used). Each puff draws, in order: an
  offset `rng[0, 28) - 14` across, `rng[0, 28) - 14` along and
  `rng[0, 8) - 4` up (28 is `round(8 x 3.5)`, `0x90f200`); three turns
  `rng[0, 8192)`; three spin rates `rng[0, 125)`; and six pictures
  `rng[1, 13)`, one per face.
* `0x566900` seeds the galaxy's background dust with nebula 0's roll the
  same way and lays it out from the settings above (ui-layouts.md,
  "Planets screen's LOCATION tab"); the port draws it on both maps
  (`moo3_client::dust`).
* Drawing (when the map's `+0xd8` is set: on at first, the `N` key turns
  it off and on): each puff is a cube turned by its three angles
  (`0x6eb780`, one pair of columns per angle, through the sine and cosine
  tables). Each of its six faces starts from the cube's corners at the
  size (8) and spreads them 0.75 of the size (`0x90f2d8`) further apart,
  so a face lies 8 from the centre and is 28 across, and the faces cross.
  In order they are +z, -z (picture across x, down y), -x, +x (across y,
  down z), -y, +y (across x, down z). Each is two triangles, corners
  `(1,1) (0,1) (1,0)` and `(0,1) (1,0) (0,0)`, drawn with mode `0x84`
  (`0x778d10`), which adds light. A face's light is the area of its
  first triangle on screen, divided by the view's scale squared (the
  projection's `+0x14`, pixels a parsec) and by the size squared times 6,
  capped at 0.95 (`0x90f350`). The depth shade (`0x568840` of a third of
  the depth, range 500, between 0.7 and 1) scales the puff and its light;
  it is 1 at every height a star has. When the graphic detail
  (`0x97a048`, from `GraphicLevelDetail`) is above 1, each angle grows by
  its rate times the frame's time.

The port draws the puffs projected straight down onto its flat map
(`moo3_client::nebula`, `nebula.wgsl`), after the stars, banners and ships, as the original
does, so a star inside a nebula takes on its colour. The original's
screen has 32 steps a colour. Rounding the picture, its light and their
product down to those steps, face by face, gives 1.02 times the light of
the capture of the first turn, where the plain sum gives 1.73 (9.71). The
two nebulae on that capture and the port's have the same clouds in the
same places.

## Star systems

After the map, every normal star gets a system from the star sheet (see
[star-system-generation.md](star-system-generation.md)). The port gives
each system its own random stream keyed by star id.

## Starting positions (`0x405260`, `mPopulateGalaxy`)

Settings: `SystemEvalModifiers.txt`, table `HomeworldSelection`, loaded by
`0x404230`: `MinHomeworldSize` (6), `MinHomeworldSeparation` (3 lane
jumps), `MinStarLanes` (2), `ClusterMod` (4); the others are not read by
this code. `E` below is the number of empire slots, Orion (slot 0)
included.

1. **Orion** takes the centre star: the original picks the best system
   for slot 0's species (as in step 4) and swaps it to star 0.
2. **Candidates** (`0x40fa90`), tried up to four times while fewer than
   `E + 5` are found, the separation one lower each time (not below 0):
   mark star 0 and every star within `separation` lane jumps of it
   (`0x40f910`, walking only unmarked stars). Then, nearest the centre
   first, each unmarked star is a candidate if it has no wormhole (a star
   with one is marked and skipped) and at least `MinStarLanes` lanes; each
   new candidate marks every star within `separation` jumps (walking
   through marked stars too).
3. **Groups**: each empire in slot order goes to the inner group if its
   race's senate pick (`_Senate`) says 2, the outer group if it says 1,
   else on `rng[0, 2) != 0` to the inner group. The inner group are the
   Orion Senate's members (see `senate.md`); every shipped race picks
   random except the Ithkul, who pick no. Then `(E + 5) / 2` times: two rolls in `[0, inner)` swap those
   two if they differ, then the same for the outer group.
4. **Antaran X**: five times, `rng[1, candidates)` picks a candidate
   (never the first) and removes it; those become `AntarX01` to
   `AntarX05`.
5. **Spread**: with `n` candidates left, `spread = n - ClusterMod` if
   `ClusterMod + E < n`, else `E`. Inner then outer, the `k`-th empire
   (from 0) gets candidate `round(k · spread / E)`, as long as its own
   slot number is below `n`.
6. **Home system** (`0x406180`, scoring in `0x405ff0`): for each empire,
   the system anywhere in the galaxy with the highest total habitability
   for its species, among those whose best planet is from
   `MinHomeworldSize` to 3 above, is swapped (`0x40ff40`) with the
   candidate star, so the system moves and the positions stay. An empire
   left without a candidate stays in that system. Ported
   (`homeworld::place_homeworlds`); see "The home system swap".

## The home system swap (traced and ported 2026-12-18)

Step 6 and Orion's step 1 above, from `0x405260`. For each empire in slot
order, the New Orions first:

* `0x406180(slot, player, &planet, &star)` scores every system with
  `0x405ff0`. It keeps the highest total (strictly above the best so
  far, starting from 0, so the first on a tie) whose best planet's size
  (planet slot `0x55c`) is from `MinHomeworldSize` to 3 above (`0x9577e8`).
  It returns that planet and that system's star index, or fails when none
  scores above 0.
* `0x405ff0(system, slot, player, &found, &orbit)`:
  * A system whose star slot `0x6c` answers true scores 0. Ordinary
    systems are `tStar` (built in `0x406880`, constructor `0x6d4840`);
    its slot `0x6c` (`0x6d78e0`) is the low byte of the count of the
    star's empire systems (`tSystemImp` list `+0x12c`/`+0x130`; the
    constructor `0x6d9700` adds itself through star slot `0x64`). Black
    holes (`0x6c8ec0`) and neutron stars (`0x6c8ff0`) always answer 0 and
    have no planets. At generation the only empire systems are those
    `0x4062d0` builds (empire slot `0x554`, `0x675c00`) for homes already
    placed, so Orion's star and every earlier empire's home score 0. A
    system swapped out of a home's place has none and can still be picked.
  * Each planet adds its worth (planet slot `0x264`, `0x6a81e0`, mode 2,
    an int) to the total. The best planet is the highest worth strictly
    above a threshold (`cmp; jle` at `0x4060f4`).
  * The threshold is `IdealValues` (`SystemEvalModifiers.txt`) read by
    position: `0x404230` fills `0x9577c8[row]` from data column 4 (the
    second `MinIdealPlanetVal`, 5 in every shipped row) of data rows 0 to
    7 in file order, not by `Actual Species Number`. `0x405ff0` indexes it
    by the empire's species (empire `+0x80`, slot `0x174`), row 0 when
    that is above 7. A missing cell keeps the old value.
  * The total counts only when a planet is at least `MinHomeworldSize`.
  * Planet slot `0x550` (`0x406160`, byte `+0x6c`) means "is a moon":
    `+0x6c` is the parent planet's orbit (0 for a planet round the star)
    and `+0x6d` the planet's own orbit (counted up from the first orbit,
    capped at 8, at `0x40787d`) or a moon's index 1 to 5 (`0x4083a0`).
    Moons are in their planet's `+0x108` list, never in the star's, so the
    test never excludes anything here.
* **The worth in mode 2** (`0x6a81e0`): the planet seen perfectly (slot
  `0x584(-1)`), no view check. 0 when the planet has an owner (`+0x14`
  not -1), or when no region is free: one that is empty and nobody's or
  this player's, or whose people are the empire's species and race. Else
  planet slot `0x260` (`0x6a80f0`, the port's `settling::base_value`
  with the player's modifiers), with none of mode 0's situation factors
  or climate divide. Turned to an int by `0x6f3bb0`: truncate toward zero,
  then add 1 when any fraction bit is set (ceiling for positive values;
  -1.5 gives 0).
* The homeworld replaces that planet (`0x4106b0` with the star and the
  planet's orbit). Then `0x40ff40(found, candidate)` swaps the two
  systems. The star object moves with its planets: its name (`+8`, from
  `0x4091f0`), luminosity class (`+0x78`), spectral letter (`+0x7c`),
  temperature, luminosity, mass, `+0x98` and seed (`+0x74`); its index
  (`+4`) and the planets' `+0x148` are updated. The position (`+0x28`)
  and the `+0x48` vector, the star's lanes, stay with the place.
* Orion goes first, swapped to star 0, and its star is then renamed
  "Orion" (`0x6ea130` in `0x405260`). Each empire in slot order then goes
  to the candidate step 5 gave it (`abStack_2f0`). With no candidate left
  it stays where its system was found.

**In the port** (`moo3_sim::homeworld::place_homeworlds`, `best_system`,
`score_system`, `site_worth`, `swap_systems`): as above. A system scores 0
when any planet in it has an owner, which at generation is the same test.
The star's kind moves with the system too (the original's black holes are
their own class). Nebulae stay with the place, as the original draws them (the star's
`+0x20` moves with the star object but is never read for anything that
matters; see "What a nebula does"). When no system scores above 0, the port
builds the homeworld in the starting star's own system as before (the
largest population limit among planets of homeworld size); what the
original does then (plan 9.7): `0x405260` goes on with the next empire and answers
0, which its caller (`0x404780`) does not look at, and at its end deletes every
player with no capital. So the empire is not in the game. The port keeps giving it a
home, since a person must not lose their seat to a poor galaxy. The fixtures' games and the golden
hashes do not change, since their tests build no homeworlds; every new
galaxy with the install's rules does.

## Still open

* What a lane's level, a wormhole's flag and length, and a nebula's
  shape number change in play.
* The Antaran X systems' contents (`0x40a780` hands out techs only and
  makes no systems) and the Guardian.
* A height clamp at the start of `0x40a9f0` (compares with -125) that
  never matters for the shipped shapes.
