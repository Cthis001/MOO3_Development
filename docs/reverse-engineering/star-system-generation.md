# How the original generates star systems and planets

Ghidra pass for plan item 3.4, on the GOG v1.25 `moo3.exe`. In our own
words; no decompiled code is kept in the repo. All tables named here are in
`Spreadsheets/MOO3_Starsheet_EXP.txt` unless another file is given.

## TL;DR

* One function, `0x406880`, builds a whole system: the star, its planets,
  and each planet's moons. It is a small physics model: spectral class, then
  luminosity and mass, then radius, then which orbits are usable, then for
  each planet its size, minerals, biodiversity, gravity, atmosphere,
  albedo, greenhouse effect and temperature.
* Each system has **its own random generator**, seeded from three bytes
  stored on the star (`+0x74..0x76`). Our rewrite uses its own RNG streams
  (one per system), so systems stay independent the same way.
* Almost every choice is "roll against a cumulative-probability row": roll
  in `[0, limit)`, then take the last column whose cumulative value is at
  most the roll (details below).
* **Original bug**: the star's mass is meant to be interpolated between a
  lower and an upper bound, but the random term is added to the wrong
  variable, so **every star gets exactly the lower-bound mass**. Mass
  feeds the planet-size table, the star's age and the orbital periods.

## Helpers this pass relied on

The 48.16 fixed-point helpers were given proper prototypes in the Ghidra
project (script `tools/re/ghidra/ApplySigs.java`), so the decompiler
tracks which value each operation writes. New ones identified:

| Address | Operation |
|---|---|
| `0x6f3da0` | parse decimal text into fixed point (integer part, then fraction truncated toward zero) |
| `0x6f3fb0` | square root, **rounded to nearest** |
| `0x6f4410` / `0x6f4450` | `*=` / `/=` |
| `0x6f43d0` / `0x6f41e0` | `+=` / `=` |
| `0x6f48c0` / `0x6f48e0` / `0x6f4900` / `0x6f4930` | `+= int`, `-= int`, `*= int`, `/= int` |
| `0x6f4a70` / `0x6f4ac0` | `+ int`, `- int` (to a new value) |
| `0x6f4c70`, `0x6f4690`, `0x6f4b10` | int times fixed |
| `0x6f3b30` | to int, truncated toward zero |
| `0x6f6180`, `0x6f61f0`, `0x6f6270`, `0x6f63b0` | spreadsheet: table by name, column by name, row by name, cell |
| `0x6f62f0`, `0x6f6350`, `0x6f6430` | column heading, row heading, row count |
| `0x6f67b0` | random integer in `[lo, hi)` (Wichmann-Hill) |

## Cumulative rolls

Tables such as `LuminClassProb` have a "Cumulative Probability" row where
each column holds the total of all earlier columns' probabilities, plus a
final `Limit` column (named `Cum. Prob.` in some tables) holding the grand
total. The game rolls `r` in `[0, Limit)` and walks left from the column
before `Limit`, stopping at the first column whose value is `<= r`. A column
is therefore picked with probability (next column's value minus its own)
divided by the limit. Columns whose cumulative value equals the next one's
are never picked.

## Constants (`Constants` table, read by `0x404030`)

| Row | Value | Use |
|---|---|---|
| `k_SB` | 8.84 | star radius from luminosity and temperature |
| `k_IR` | 0.02957855 | innermost usable orbit from luminosity |
| `Region_Divisor` | 505 | stored; used elsewhere |

`PlanetEcosystemDensity` (5 × 5) is also cached here (`0x9eba1a`).

## The star

1. **Luminosity class**: cumulative roll on `LuminClassProb`. Only Ia, Ib,
   II, III, IV and V can come up (Ia+, VI, D, N and B have zero weight).
2. **Spectral class** (O to M): cumulative roll on
   `SpectralClassFromLuminClassProbCum`, row = luminosity class.
3. **Subclass** (0 to 9): cumulative roll on `SpectralSubclassProbCum`, row
   = spectral class. Class and subclass make a code such as `G2`.
4. **Temperature** (kelvin, integer) = `AbsLuminFromLuminClassAndSpectralClass`
   at column `G2`, row `Stellar Temperature: T`. Stored at `+0x80`.
5. **Luminosity** (solar units, `+0x88`): from the same table, take the
   values for the *previous* and *next* luminosity classes (rows `Previous
   Class` / `Next Class` of `LuminClassProb`) at the star's spectral code.
   With `u` a random integer in `[0, 100)`:
   `L = L_next + (L_prev - L_next) * u² / 10000`.
6. **Mass** (solar masses, `+0x90`): the intended formula is the same
   interpolation between `SolarMassFromLuminSpecClassLowerBound` and
   `...UpperBound` (row = luminosity class, column = spectral code). Because
   of the bug above, the result is always the **lower bound**. A random
   number is still drawn for it.
7. Star name (`0x4091f0`, with the star's own generator): table
   `Starnames` in `StarNames.txt` has a column per spectral letter and
   luminosity class (`G V`), then `BLANK`, then `S NS` and `S BH` for
   neutron stars and black holes (named the same way when galaxy
   generation makes them). It draws a row in `0..rows`; a row already
   drawn in that column (by any star) is drawn again, and a drawn row
   stays used even when its cell is empty, in which case it draws again.
   When every row of the column has been drawn, it tries the next column
   (only from columns before `BLANK`), then the one before, and otherwise
   gives up with "Unnamed Star". Classes with no column (`Ia+`, `VI`) are
   "Unnamed Star". The used rows live in a global per-column list that
   galaxy generation clears first. The rewrite names stars after making
   the systems, nearest the centre first, from a stream of its own
   (`moo3_sim::galaxy::name_stars`), so the names did not move any other
   random draw.
8. **Radius** (`+0x98`): `sqrt(L / k_SB) / ((T div 1000)² / 100)`, with
   `T div 1000` an integer division.
9. **Innermost usable orbit**: `d_min = k_IR * sqrt(L)` in AU. Walking the
   `OrbitRadius` rows from the outermost (orbit 10, 77.2 AU) inward, find
   the outermost orbit whose AU value is below `d_min`; the first usable
   orbit is the next one out. If none is below, the first orbit is 1.
   Stored at `+0x55`.
10. **Age** (`+0xa0`, millions of years): random in
    `[0, round(min(10000 / M³, 15000)))`. Its value in billions of years,
    rounded (`(age + 500) div 1000`), picks the row (by position, not by
    heading) of `PlanetMineralRichness` and `PlanetBioDiversity`.
11. If the first usable orbit is above 8, the system has no planets.

## Planets

12. **Count**: cumulative roll on `NumPlanetProb` (0 to 9), then reduced
    until the last planet's orbit is at most 8. Stored at `+0x54`. Planets
    take consecutive orbits starting at the first usable one.

For each planet, at orbit `n`:

13. **Size** (1 to 12; it is also the planet's number of regions): pick the
    `PlanetSizeProbCum` row for the star's mass (walking rows from the
    largest mass heading down, the first heading below the mass), then a
    cumulative roll on that row.
14. The planet object is created (`0x692ba0`, `tPlanet`, `0x1b0` bytes),
    which draws one more random number in `[0, 500)` (stored as a short at
    `+0x9c`, purpose unknown).
15. **Mineral richness** (`+0x90`, 0 to 4): cumulative roll on
    `PlanetMineralRichness`, row = star age in billions of years, minus 1.
16. **Biodiversity** (`+0x98`, 0 to 4): same on `PlanetBioDiversity`; 2 if
    the roll finds nothing.
17. **Gravity** (`+0x94`, 0 to 4): `clamp((size + minerals + 1) div 3, 1, 5) - 1`.
18. **Atmosphere** (`+0x7a`, 10 to 120): `r` random in `[0, 80)`; on
    `PlanetAtmosFactor` row `size - 1`, take columns
    `c = r div 10 + gravity` and `c + 1` (0-based), and interpolate:
    `a + (b - a) * (r mod 10) div 10`.
19. **Base temperature**: `T_eq = T_star * sqrt(R_star / (2 * d))`, with `d`
    the orbit's radius in solar radii (`OrbitRadius`, column `Rsol`).
20. **Albedo** `A`: cumulative roll on `PlanetAlbedoProb` (0.0 to 0.9);
    0.1 if none.
21. **Greenhouse** `G`: `g` = `PlanetGreenhouseFactor` at row
    `atmosphere div 10 - 1`; `u` random in `[0, 10000)`;
    `G = round((u / 10000)² * g + 1)`.
22. **Surface temperature**: `T = T_eq * ((1 - A) * G)^(1/4)` (two square
    roots), clamped to 55..2300 K.
23. **Temperature index** (`+0x79`, 10 to 100):
    `trunc(sqrt((T - 50) / 25) * 10 + 6)`. Species habitability compares
    this and the atmosphere value with each species family's
    `Temp_factor` and `Atmosphere_factor` (`habitability.txt`).
24. **Year length** (`+0x70`, Earth years): `sqrt(a³ / M)` with `a` the
    orbit's AU value.
25. **Regions** (`0x408e80`): one region per size step. For each, an
    ecosystem density is drawn by weight from `PlanetEcosystemDensity`,
    column = the planet's biodiversity (the column comes from virtual
    slot 25 of the `tPlanetBase` interface, `0x4090e0`, which returns
    biodiversity at `+0x98`); rows are density +2 (very dense) to -2 (very
    sparse). The weighted list (`0x4201c0` add, `0x420760` pick) inserts
    each entry at the front and skips zero weights; with the threshold
    constant `"0"` the pick is a plain roll in `[0, total)` walked in list
    order. Then terrain in `[0, 3)`. Moons get regions the same way.

    The planet constructor (`0x692ba0`) also rolls a value in `[0, 500)`
    into `+0x9c` before anything else; probably the planet's picture.

## Moons (`0x4083a0`)

Up to 5 attempts, with 5 moon slots per planet:

26. Roll in `[0, 1000)` on `MoonSizeProbCum`, row `12 - planet size`,
    walking left from the `-100` column; the column heading is the moon's
    size relative to the planet (0, -1, ... -11, or -100 for none).
    `moon size = planet size + relative size`; no moon if that is not
    positive.
27. A moon costs `MoonSlots[relative size]` slots and is skipped if fewer
    are left.
28. Minerals, biodiversity, gravity, atmosphere and greenhouse are rolled as
    for planets, with albedo defaulting to 0.5.
29. **Tidal heating**: with `f = [0.25, 0.5, 1, 2, 4]` indexed by the
    *planet's* gravity and `i` the attempt number (1 to 5),
    `h = f + 1 - i`; if `h > 0` the moon gains `8 * h²` kelvin. Then the
    same clamp and temperature index as planets.
30. The moon is stored as a satellite record (`0xb8` bytes) on the planet.

## Homeworlds

`0x405260` populates the galaxy: for each empire it picks a system
(`0x406180`, scored by `0x405ff0` within a distance band), reads a
homeworld template (`0x410c90`), builds the planet (`0x4106b0`) and its
moons (`0x4116c0`).

* **Template** (`HomeWorldDefault.txt`): the table by species family
  (2 `GeodicHomeWorlds`, 3 `CybernetikHomeWorlds`, 19 `ElderHomeWorlds`,
  others `StandardHomeWorlds`). The rows are split into five equal blocks,
  one per difficulty level, and a row is drawn at random within the block;
  the `Difficulty` column is read but not used. Per region, 7 columns from
  `R1Terrain`: terrain, ecosystem density, fertility (read, unused), pop and
  three DEA levels. Elder rows also set `MinTech`/`MaxTech`.
* **Planet** (`0x4106b0`): size = `NumRegions`. Minerals and biodiversity
  come from the race record when it has them (bytes `+6` < 6 and `+7` < 5),
  else from the template. A record starts with 255 in both (`0x6cb3a0`); only
  CUSTOMIZE's picks set them (`_PMine` and `_BioD`, read at `0x6cb6b0`;
  `homeworld::CustomPicks::homeworld`, plan 9.7). Gravity is the template's when at least 1, else
  the species family's (a 21-entry table at `+0x5c` of the species
  database). The temperature index and atmosphere are the species' ideal
  (`Temp_factor`, `Atmosphere_factor`) plus `u - 5` and `v - 5` with `u`,
  `v` in `[0, 11)`, rerolled while both are 0: a homeworld is never
  perfect on both. Regions take terrain, ecosystem and population from the
  template.
* **Moons** (`0x4116c0`): `StandardHomeWorldMoons`, row = species family:
  `NumMoons` copies, each with the row's gravity, biodiversity, minerals,
  atmosphere, temperature index (`Temp`, equal to the species'
  `Temp_factor`) and (terrain, density) regions.

## Still open

* Homeworld buildings (`*HomeWorldBuildings`). The species gravity table,
  the homeworld's orbit (it replaces the chosen system's best planet) and
  the fourth-region ecosystem tweak are in [`population.md`](population.md).
* What the terrain values mean.
* Asteroid belts and nebulae: settled. The original never reads
  `AsteroidFieldProb` or the `AsteroidSize` tables, so it makes no belts,
  and a nebula's `NebulaEffects` are gathered and thrown away
  (`moo3_sim::galaxy`); a nebula is only drawn on the map.
* Whether to keep the mass bug. Keeping it makes galaxies look like the
  original's; fixing it gives heavier stars, so larger planets, shorter
  ages and shorter years. The rewrite keeps it by default behind a rules
  switch (`StarMass::LowerBound`), so the choice can be revisited.
