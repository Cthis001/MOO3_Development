# Population: climate classes, limits and growth (plan item 3.5)

These notes come from reading the decompiler output and disassembly of the GOG
`moo3.exe`. No decompiled code is copied here. All arithmetic is in the
game's 48.16 fixed-point type (see [`combat-and-columns.md`](combat-and-columns.md)).
The port is in `moo3_sim::population`, and the tables are in
`moo3_data::rules::population`.

## Tables

`0x6c9c00` loads `habitability.txt` into one race-table object, and
`0x6b8840` loads `Population.txt`. The ones used here:

| Table | Stored as | Used for |
|---|---|---|
| `PlanetHabitability` | per species: `Temp_factor`, `Atmosphere_factor` | ideal climate |
| `PlanetRings` | `int(diameter² × 25)` for 8 rings | class limits |
| `PopCapSize` | slots 1 to 12 by planet size (slot 0 is 0) | base limit per region |
| `PopCapRing` | 8, by class | limit multiplier |
| `SubterraneanMods` | rows 1 to 12 into slots 1 to 12 (see below) | lifestyle bonus |
| `FlyMods` | 12, by `round(atmosphere / 10) - 1` | lifestyle bonus |
| `AquaticMods` | 10, by `round(temperature index / 10) - 1` | lifestyle bonus |
| `EcosystemMods` | 6: no ecosystem, then densities -2 to 2 | limit multiplier |
| `FertilityLevel` | `[density][class]`, 1 to 9 | growth rate index |
| `MaxGrowthRate` | slots 1 to 9 (slot 0 is -1) | growth rate |

Decimals are read with the fraction truncated, so 1.6 is just under 1.6 and
`1.6² × 25` comes out as 63, not 64. The shipped limits are 0, 63, 255, 575,
1023, 1600, 2303 (and 2500, which is never compared).

**Off-by-one in `SubterraneanMods`.** The loader reads rows 1 to 12
(0-based, so skipping the first) into slots 1 to 12, and the lookup is by
planet size. Slot `s` therefore holds the row labelled `s + 1`, and slot 12
is left at 0. The port keeps this.

## Climate class (`0x6ca800`)

The distance is `(Temp_factor - temperature index)² + (Atmosphere_factor -
atmosphere)²`, read from the planet (`0x6b1370`) and truncated to an
integer. The class is `i + 1` for the highest `i` in 0 to 6 whose ring limit
is below the distance; otherwise it is 0 (Paradise). Class 7 (R2) is
anything past the R1 limit. The planet caches the class per species
(`0x6b1430`). A planet marked uninhabitable (its byte at `+0x18` is -1) is
always class 7.

## Population limit (`0x6b1e30`, per region `0x6ca950`)

For a race on a planet:

1. The class drops by an empire value (empire slot `0x358`, probably
   habitability technology), but never below 1. So **Paradise is treated
   as Sweet Spot** for limits.
2. For each region:
   `v = MaxPop modifiers + PopCapSize[regions]`, then the lifestyle bonus
   from `racemodifiers.txt`'s `Environ` column (1: `SubterraneanMods[regions]`,
   2: `FlyMods[...]`, 3: `AquaticMods[...]`), then `× PopCapRing[class]`,
   then `× EcosystemMods[density]`. The result is at least `1 + MinMaxPop
   modifiers`. The lifestyle and class steps run only when the race is
   found in the race table.
3. The limit is the sum over regions divided by the planet's size (a 64-bit
   integer divide on the raw value, truncating). It is a per-region limit.

## Growth (`0x6bccc0`)

Per race per region, when the population `P` is above 0:

- `fertility = FertilityLevel[density][class]`, or 1 when the population
  has no region (density -4). `rate = MaxGrowthRate[fertility]`.
- `L` is the limit above and `L' = L + L / 10`.
- `food` is the weighted share of food needs met: `(x × BioFood + y ×
  MinFood) / (BioFood + MinFood)`. The weights are the race's
  `racemodifiers.txt` columns divided by 100, and `x`, `y` are the met
  shares the caller passes.
- **Fed** (`food` at least 0.5): if `food < 1`, `rate ×= (food - 0.5) × 2`.
  Then `rate = rate × mPopGrow multipliers + mPopGrow additions`, and
  `r = rate × (L' - P) / L'`.
- **Starving** (`food` under 0.5): `rate = (MaxGrowthRate[9] +
  MaxGrowthRate[1] - rate) × (food - 0.5) × 2 × 5`. The 5 is a constant set
  at start-up. Then `rate = (rate + StrvRate additions) × StrvRate
  multipliers`, and `r = rate × (1 - (L' - P) / L')`. A starvation flag is
  set.
- `delta = r × (P + L' - L)` goes to the population (vtable slot `0x34`).

So a fed population grows fastest when small, and growth stops at `L'`, 10%
over the limit. Above `L'` the population shrinks.

### The other growth function is dead code

[`economy-formulas.md`](economy-formulas.md) describes `0x6b6aa0` (bands
from `PopulationGrowthPlanet`, multipliers from `PopGrowth`). Its only
caller, `0x6b6340`, calls it from blocks the decompiler marks unreachable,
and the only other reference is a data table. The disassembly also shows
that two of its three bands do not depend on the population at all
(`L - 0.9 L` and `L - 0.75 L`). The port follows `0x6bccc0`.

## Still open

- The modifier stack (`MaxPop`, `MinMaxPop`, `mPopGrow`, `StrvRate`) and
  the empire's class shift; the port takes them as inputs.
- Food (`x`, `y`): the economy, plan item 3.6.
- Migration (`0x6b7000`, see [`economy-formulas.md`](economy-formulas.md)).
- Choosing each empire's home system by habitability (`0x406180`,
  `0x405ff0`, which sums slot `0x264` per planet) and building homeworlds
  at the starting stars.
