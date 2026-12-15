# Economy formulas: modifiers, population, farming, industry, research (Ghidra pass 6)

Notes from the sixth pass over `moo3.exe`. They are written from reading the
decompiler output. No decompiled code is copied here. Addresses are virtual
addresses in the GOG `moo3.exe` (image base `0x400000`). All arithmetic below
is in the game's 48.16 fixed-point type (see
[`combat-and-columns.md`](combat-and-columns.md)).

How sure each part is: the modifier stack and the order of operations are
clear. The *meaning* of some intermediate values (which planet field is
"capacity", what the two population thresholds are) is inferred from the
sheet layout. Those spots are marked "probably".

## TL;DR

- **Every economic number is "base, plus additive modifiers, times
  multiplicative modifiers".** One modifier list holds tagged entries with an
  operator character (`+`, `-`, `*`, `/`). Additive entries are summed onto a
  start of 0; multiplicative entries are multiplied onto a start of 1. The
  tags are the 8-character names in `Modifiers/Modifier Scale` (`ManufCap`,
  `BioHaEff`, `ReseaEff` and so on).
- **Each planet economy area (DEA) has the same two formulas.** Capacity =
  `BaseCapacity` for the area type, run through the `...Cap` modifiers and a
  region factor. Output per turn = workers x `BaseEfficiency` for the type,
  run through the `...Eff` modifiers.
- **Industry also burns minerals.** `FactoryConversionRate` (4 down to 1
  minerals per unit, chosen by a modifier level) limits what industry can
  make from the minerals on hand.
- **Population growth** is `0x6bccc0`, driven by `MaxGrowthRate` and
  `FertilityLevel` ([`population.md`](population.md)). The piecewise
  function this pass first took for growth, `0x6b6aa0`, weighs a region
  as a place for another region's growth to settle.
- **Migration uses `StayPercentage`.** Each turn a region's growth can
  leave it: a d100 roll against the species' stay percentage plus a
  `GrowPush` modifier. A second step moves a share of a crowded or
  restless region's people to a planet that pulls them
  ([`migration.md`](migration.md)).

## The modifier stack

A modifier list is a vector of 40-byte entries. Each entry has a value at
`+0x10` (fixed) and an operator character at `+0x18`. The 8-character tag
is in the entry's first words (`tModifierTag`, built at `0x5608b0`).

| Function | Start value | Applies |
|---|---|---|
| `0x418260` | 0 | `+` adds the value, `-` subtracts it. Other entries are skipped. |
| `0x418440` | 1 | `*` multiplies (fixed multiply), `/` divides (fixed divide). Other entries are skipped. |

Lookups go through `0x667cb0(list, tag, scope, ...)`, which collects every
matching modifier from the planet, the empire and the race into the list.
Callers then do:

```
value = (base + additive_sum(list)) * multiplicative_product(list)
```

and usually clamp the result at zero. Order matters for the rewrite: all
additive terms go in before any multiplier, and multipliers compound with
each other (they multiply, not add).

## Economy areas (DEAs)

> **Update (plan item 3.6):** output is capacity times efficiency, with
> population entering through a staffing fraction. See
> [`economy-turn.md`](economy-turn.md).

The DEA classes are `tFarmDEA`, `tMineDEA`, `tIndustryDEA`, `tResearchDEA`,
`tGovDEA`, `tMilitaryDEA` and `tRecDEA`, all derived from `tDEA`. Their vtable
slots line up, so slot 18 is always capacity and slot 29 always output.
`0x667f90` loads `DEATables.txt` once into globals. The two rows of
`BaseCapacity` go to two arrays indexed by area type (1 = Bioharvest,
2 = Mine, 3 = Industry, 4 = Research, 5 = Government, 6 = Military,
7 = Recreation, 8 = Spaceport).

### Capacity (slot 18)

Same shape for farm, industry and research (`0x66aaa0`, `0x66c8b0`,
`0x66eb80`):

```
cap = (BaseCapacity[type] + sum(XxxCap +/-)) * product(XxxCap * /) * region_factor
cap = max(cap, 0)
if asked and the area has a bonus source: cap += bonus      (0x66a790)
```

The tags are `BioHaCap`, ` MineCap`, `ManufCap` and `ReseaCap`. The
`region_factor` sits at `+0x28` on the area object (probably the size of the
planet region given to this area).

### Output (slot 29)

**Research** (`0x66ece0`):
`points = workers * ((BaseEfficiency[Research] + sum(ReseaEff)) * product(ReseaEff))`,
added to the area's running total. `BaseEfficiency` for research is 10 in the
shipped data.

**Industry** (`0x66cb40`): the same base, with `BaseEfficiency[Industry]` (20)
and `ManufEff`. Then `ManuConv` (an additive level) picks a column of
`FactoryConversionRate` row `Minerals`: `Base` = 4, `+1` = 3.2, down to `+6` =
1. A second, optional conversion uses `ManuConB` and the `BioHarvest` row.
The amounts computed are workers x efficiency x rate / 10.

**Industry, applying it** (`0x66cdb0`): the wanted output is capped by the
minerals on hand (a field of the planet economy). The minerals used are
taken off the stock. If minerals run short, output appears to be scaled
down by have / need. The second conversion works the same against a second stock
(probably bio-harvest goods). The results go into the area's output total.

**Farming** (`0x66ac50`):

1. `BioHRing` gives a ring (orbit band). The farm only works if the planet's
   ring is within that value + 4.
2. The planet's fertility class (0 = Toxic to 8 = Lush) picks the base,
   probably from `FertilityEfficiency` (0, 0, 0.5, 1, 2, 3, 5, 8, 12).
3. For Subsistence and better, a biodiversity bonus from `FertilityTerrainMod`
   (by environment and terrain) is added as an extra `BioHaEff` modifier. It
   is halved for class 3 and probably doubled for class 8 and up.
4. `food = workers * ((base + sum(BioHaEff)) * product(BioHaEff))`.

Mining (`tMineDEA`) follows the same pattern with `MineEfficiency` and
`MineralTerrainMod`; it was not traced line by line.

## Population growth

> **Update (plan items 3.5 and 5.9):** the growth the game runs is
> `0x6bccc0`, driven by `MaxGrowthRate` and `FertilityLevel`
> ([`population.md`](population.md)). `0x6b6aa0` below is not growth: it
> is the weight of a region as a destination for another region's
> growth. The steps below are this pass's first reading; the checked
> version, with which side of each gap the people are on, is in
> [`migration.md`](migration.md).

`0x6b8840` loads `Population.txt`. Arrays by index:

| Sheet table | Shape | Used for |
|---|---|---|
| `StayPercentage` | 21 races | Migration roll |
| `PopulationGrowthPlanet` | 8 environment classes (Paradise, SweetSpot, G1, G2, Y1, Y2, R1, R2) x 3 rows (NaturalLimit, Overcrowding, MaxPop) | Growth rates |
| `PopulationPushFactor` | 8 classes | Push toward emigration |
| `PopGrowth` | 11 levels x 2 rows (Jobs Multiplier, Fertility Multiplier) | Growth scale |
| `PushFactor`, `PushPullPlanet`, `PushPullRegion` | small lists | Migration weights |

**Growth for one race on one planet** (`0x6b6aa0`, cached per race per turn):

1. Find the planet's environment class for this race. Take its three rates:
   `NaturalLimit`, `Overcrowding` and `MaxPop`.
2. Take the planet's population limit for this race (`cap`), and two lower
   thresholds: `cap` times each of two constants from `PopMisc`.
3. Growth points `g` start at 0. They are added up in bands, each one only
   if its gap is positive:
   - gap to `cap`, times 1000, times `MaxPop`;
   - gap to the higher threshold, times `Overcrowding`, times 1000;
   - gap to the lower threshold, times `NaturalLimit`, times 1000.

   So a planet far below its limits grows through all three bands, and one
   near its limit only through the first. (Probably. Which side of each gap
   is the current population needs checking against a running game.)
4. Scale: `m = JobsMult[jobs_level] + FertMult[fertility_level]`, where
   each table value first goes through its own `JobsMult` or `FertMult`
   modifiers. Note that the two multipliers are **added**, not multiplied.
5. `growth = round(g * m)`, clamped at zero. The rounding is round-half-up
   on the fixed value (`0x6f3b50`), not truncation.

## Migration

> **Update (plan item 5.9):** this section was a first reading and mixed
> two steps. [`migration.md`](migration.md) has both as ported: the
> growth spill (`0x6b6340`, with `0x6b68d0` and `0x6b6aa0`) and
> migration proper (`0x6b7000`, with the push score and the
> `PushPullPlanet` and `PushPullRegion` pulls).

`0x6b6340` runs once per star per turn and walks every region there. For
each one, the amount that leaves comes from `0x6b68d0`:

- **Growth of 0.02 or less.** `push = (pop x 10 - limit x 1000 x 0.0075) / 10`
  when that is positive. 0.0075 and 0.02 are constants in the exe, not
  sheet values.
- **Growth above 0.02.** Roll d100 with the game RNG. If the roll is over
  `StayPercentage[species]` plus the `GrowPush` modifier, the whole of
  the turn's growth leaves.

Positive pushes are queued as migrants (16-byte records) and placed in a
second pass, by the weight `0x6b6aa0` gives each other region.

## What this means for the rewrite

- Build one `Modifiers` type with `add_sum()` and `mul_product()`, and use it
  everywhere. The formulas are then short and table driven.
- Keep 48.16 fixed point and the exact rounding: truncation for most
  conversions, round-half-up for population. That keeps the results
  matching the original and deterministic across machines.
- The sheet values are base numbers only. The order of operations and the
  constants 0.02, 0.0075, x1000 and /10 live in code, so they need a Rust
  constants module with comments pointing here.

## Open items

- Confirm step 3 of growth (direction of each gap) with a save-game test.
- `tRecDEA` and `tMilitaryDEA` are in
  [`government-unrest-research.md`](government-unrest-research.md),
  "Military and recreation areas" (pass 168). Government
  buildings, tax income, unrest, research spending and order names are in
  [`government-unrest-research.md`](government-unrest-research.md).

## Military areas (`tMilitaryDEA`, pass 26)

> **Update (pass 168):** this first reading named the lists wrongly. The
> base row goes on the area's own region, levels 2 and 3 on the planet,
> and 4 and 5 on the owner's side of the system, level 5 also reaching the
> owner's systems one lane away. See
> [`government-unrest-research.md`](government-unrest-research.md).

Slot 4 (`0x66d1f0`) works like the government area's:

```
eff    = (0x959914 + sum(MilEff)) x product(MilEff) x (area factor, slot 10 of the planet)
         x (planet factor, 0x6692e0)
govmod = 0x686b30(empire slot 0x17c, column 2)      (a Governmod value)
level  = slot 18 (+0x48) of the area, as an integer

planet:  MilStack += MilDEA[level].ExtraRgn                    (`+`)
         MdUnrest -= MilDEA[Base].UnrestRed x govmod x eff     (`-`; also kept at +0x40)
level 2+: the system: MdUnrest -= MilDEA[2].UnrestRed x govmod x eff x MilDimRet[n][0]
level 3+: the sector, with MilDimRet[n][1]
level 4+: the empire's part of the sector, MilDimRet[n][2]
level 5:  the same with MilDimRet[n][3], and on every other sector
          of the system for the owner
```

`n` is how many level-2-or-more military areas the unit at that level
already has (planet slot `0x434`, unit slot `0x178`; slot 3, `0x66da60`,
counts them in as levels are reached). The `DraftPool` column of
`MilDEA` is not referenced by a constant address; where the draft pool
is raised is still open (see `ground-combat.md`).

