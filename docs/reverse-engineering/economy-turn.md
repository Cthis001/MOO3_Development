# The economy turn: planets, regions and economy areas (plan item 3.6)

These notes come from the decompiler output and disassembly of the GOG
`moo3.exe`. No decompiled code is copied here. Fixed-point arithmetic is
48.16 (see [`combat-and-columns.md`](combat-and-columns.md)). The tables are
described in [`economy-tables.md`](economy-tables.md). Tags are the game's
8-character modifier names (for example `MinprPop`). "Add" and "mul" mean
the sum of a tag's additive modifiers and the product of its
multiplicative ones (`0x418260`, `0x418440`; see
[`economy-formulas.md`](economy-formulas.md)).

This pass corrects one point in `economy-formulas.md`: an economy area's
output is its **capacity** times its efficiency. Population enters through
a staffing fraction that scales capacity, not as a worker count.

## Where it runs

"Aging the galaxy" (turn step 14) calls each empire's end-of-turn update
(`tEmpire` slot 44, `0x6736f0`). It reaches planets in several ways:

| Call | What it does to each planet |
|---|---|
| empire slot 70 (`0x6b5a10`) | planet slot 70 (`0x6ac820`): finished queue items are released |
| `0x6b5010` | planet slot 44 (`0x699100`), the **planet turn** below |
| empire slot 267 (`0x678b70`) | planet slot 308 (`0x6a38c0`): adds the planet's totals into the empire's |
| empire slot 346 (`0x673dd0`) | planet slot 99 (`0x6b1430`): the climate class cache for each race |

## The planet turn (`0x699100`)

In order:

1. A short counter at `+0x78` counts down.
2. **Regions** (`0x6a5760`): each region's slot 65 (`0x6c12c0`) removes
   destroyed economy areas and finished buildings. Then the planet removes
   finished planet-wide buildings.
3. **Population entries** (`0x6b5010` on the planet's list): each race's
   population runs its slot `0xb0` (growth; see
   [`population.md`](population.md)).
4. **Military points** (`0x6a9780`): a ledger of seven short counters is
   rebuilt from the `MaintAU` modifiers, the regions, buildings by kind
   (`  Cost`) and the planet's system.
5. **Unrest and morale totals** (`0x6a79e0`): four sub-totals
   (`0x6a6cf0`, `0x6a72c0`, `0x6a7030`, `0x6a76f0`) summed into `+0x168`
   and passed to the system.
6. Two small limits (`0x6a65b0`) and a debt step (`0x6ad060`).

## Jobs and staffing (planet slot 31, `0x6988e0`)

- **Population** `P` is planet slot 19 (`0x698d70`): the sum of the
  regions' populations.
- **Jobs** `J` is planet slot 135 (`0x698770`): the `Employee` modifiers
  plus each region's jobs (region slot `0xb0`).
- **Staffing** `s`: 1 when there are at least as many people as jobs,
  otherwise `P / J`. (When `P` is 0, everything is 0.)
- **Unemployment** (`+0x48`): `(P - J) / P` times a planet value (slot
  `0xa0`) when there are more people than jobs, else 0.
- Every region gets `s` (region slot 83, `0x6bf960`), which passes it to
  each of its economy areas (area slot 33 stores it at `+0x28`).

## Region output (region slot 19, `0x6bec50`)

Each region keeps up to three economy areas (`+0x64`, `+0x68`, `+0x6c`)
and adds into a ledger that is then summed into the planet (`0x6b5ba0`).
With the region's population `p` (`+0x10`) and the race's food record
(`0x6cadb0`: `BioFood`, `MinFood` as fractions):

| Ledger | Value |
|---|---|
| `+0x00` bio food needed | `p × BioFood` |
| `+0x08` mineral food needed | `p × MinFood` |
| (each area) | the area's output (below) |
| `+0x28` minerals | `+= (MineralPerPop + MinprPop add) × p × MinprPop mul` |
| `+0x20` bio goods | `+= (BioPerPop + BioprPop add) × p × BioprPop mul`, then `+= BioOutPt add × mul` |
| `+0x30` research | `+= (ResearchPerPop + TTperPop add) × p × TTperPop mul` |
| `+0x68` value in AU (integer), from rare goods here and industry later | `bio × BioDiversityMod[planet biodiversity] × EcoSystemMod[region ecosystem] × RareBioTune × BioHRare mul` plus `minerals × MineEfficiency[planet minerals] × RareMineralTune × MineRare mul`, each at least 0, truncated |
| `+0xc8` pollution from mining | `minerals × PollutionPerMineral × Pollutio mul` |
| `+0xc0` pollution from people | `p × (PollutionPerPop + PolprPop add) × PolprPop mul` |
| `+0xd8` pollution absorbed | `(PolluAbs add, times p when positive, + EcoSystemMod PollutionAbsorbed[ecosystem]) × PolluAbs mul` |

Then industry (region slot 71, `0x6bfc30`) runs each area's slot 30 against
the planet's stock, adds cement (`(CementPerPop + CemprPop add) × p ×
CemprPop mul`) to `+0x60`, turns it into points at `+0x68`
(`IndustryAUperOutput` with the `CraftsMa` modifiers) and adds pollution
from cement (`PollutionPerCementAU` × `Pollutio` mul) at `+0xd0`.

## Economy areas

Areas share one layout (`tDEA`): the type at `+0x08`, a destroyed flag at
`+0x0c`, buildings at `+0x14`/`+0x18`, a bonus source at `+0x20`, the
staffing at `+0x28`, and the last output at `+0x40`.

### Capacity (slot 18)

`cap = (BaseCapacity[type] + Cap add) × Cap mul × staffing`, plus a bonus
(`0x66a790`) when asked and the area has one. The tags are `BioHaCap`,
` MineCap`, `ManufCap`, `ReseaCap`. Where the result is clamped at 0
differs by type, as in the original:

- **Farm**: clamped, then the bonus added.
- **Mine, industry**: the bonus added, then clamped.
- **Research**: never clamped.

### Efficiency (`0x669a70`)

Given a starting efficiency `e` and the area's efficiency tag:

1. `e = max(0, e + add)`, then `e ×= mul`.
2. `e ×=` a region value (region slot 10).
3. **Gravity**: the level is `GravityEffects[planet gravity][preferred
   gravity]`. When it is above 0, `GravPen` add (as an integer) is added
   and the result floored at 0. `e ×= GravityPenalties` row `Efficiency`
   at that level.
4. `e ×= UnrestPenalties[region unrest level]` (region slot 2).
5. `e ×=` a region value (region slot 47), then a planet value (planet
   slot 136).
6. `e = max(0, e)`.

### Output (slot 29)

All are `capacity × efficiency`, added to the ledger:

- **Farm** (`0x66ac50`): only when the planet's ring (planet sub-object
  slot 23) is within `BioHRing` add + 4. `e` starts at
  `FertilityEfficiency[fertility class]` (region slot 7). For classes
  above 2 with `e` above 0, a terrain bonus `FertilityTerrainMod[species]
  [terrain]` is added as an extra `BioHaEff +` modifier: halved for class
  3, doubled for class 8. Output goes to bio goods (`+0x20`).
- **Mine** (`0x66ddc0`): `e` starts at `MineEfficiency[mineral level]`
  (region slot 6) times the region value of slot 10, which the efficiency
  step then applies a second time; tag ` MineEff`. Output goes to minerals
  (`+0x28`).
- **Research** (`0x66ece0`): `e` starts at `BaseCapacity` row 2 for
  research (10); tag `ReseaEff`. Output goes to research (`+0x30`).
- **Industry** (`0x66cb40`): `e` starts at `BaseCapacity` row 2 for
  industry (20); tag `ManufEff`. It stores `e` (`+0x40`) and capacity
  (`+0x48`), then:
  - the mineral rate `FactoryConversionRate[Minerals][ManuConv add]`
    (`+0x50`); minerals wanted `= e × cap × rate / 10` go to `+0x18`;
  - when the area has a second input (slot 44 above 0), the bio rate
    `FactoryConversionRate[BioHarvest][ManuConB add]` and bio goods wanted
    the same way, to `+0x10`.
- **Industry, applied** (slot 30, `0x66cdb0`): minerals used are the wanted
  amount capped by the planet's stock (`+0xb8`); they are taken off the
  stock (`0x6f43f0` subtracts) and added to `+0x88`. Output is `e × cap`, scaled by used / wanted when short, at
  least 0. The bio input works the same against `+0xb0` into `+0x78`, and
  adds its output too. The total goes to industry (`+0x60`).
- Government, military and recreation areas have no output in slot 29;
  their effects come through modifiers and tables.

## Starting areas, and values found since

- **Homeworld areas** (`0x4062d0`): each region gets its template's three
  `DEA` codes in turn through region slot 28 (`0x6bc870`). Codes 1 to 8
  are farm, mine, industry, research, government, military, recreation and
  spaceport (`0x669720`). A spaceport takes the third slot; anything else
  the first free of the other two. Code 0 does nothing; code 9 makes no
  area. A government area (code 5) also gets the `ImpeSeat` and `SystSeat`
  buildings (buildings are not ported).
- **Jobs** per area (area slot 32, `0x669880`): `PopulationReq` row 0 for
  its type plus `Employee` modifiers from its buildings, worked out once.
- **Farm reach**: the farm check compares the race's climate class for
  the planet (planet sub-object slot 23) with `4 + BioHRing` add.
- **Fertility level** (region slot 7) is the growth step's
  `FertilityLevel[density][class]` (1 when the region has no ecosystem).
  `FertilityEfficiency` is read at that level, so level 1 is Toxic.
- **Mineral level** (region slot 6, `0x6694d0`): planet minerals plus
  `MineralTerrainMod[species][terrain]`, 0 to 5; for a species past 20,
  the planet's minerals alone.
- **Region slot 10** is region `+0x40`, set to 1 each turn (`0x6c0000`).
  **Region slot 47** is 1 minus a share of the colony's pollution value;
  **planet slot 136** is a value on the colony, 1 by default. The port
  takes all three as 1 for now.
- **Unrest level** (region slot 2) is region `+0x1c`.
- **Race food record** (`0x6cadb0`): `BioFood` and `MinFood` as shares.

The port (`crates/moo3-sim/src/economy.rs`) runs this each turn after
growth, with the race's `racemodifiers` modifiers as the only source; the
scope argument of the modifier lookup is not checked yet.

## Planet production and food (planet slot 21, `0x69daf0`)

The ledger lives on the colony object (planet `+0x15c`), starting at
`+0xd0`. Each turn, for a planet with a colony:

1. The ledger is cleared (`0x6b5e70`).
2. Government areas get their share of seat effects (not ported).
3. Each region's output (region slot 19) is added in.
4. **Food balance**, for bio (needs `+0xd0`, produced `+0xf0`) and the
   same for minerals (`+0xd8`, `+0xf8`): produced is kept at `+0x180` /
   `+0x188` and `produced - needed` at `+0x170` / `+0x178`. The shortage
   (`+0x160` / `+0x168`) is that difference when negative, else 0. Food
   eaten (`+0x140` / `+0x150`) is the need when there is enough, else
   everything produced.
5. What industry asks for (`+0xe0`, `+0xe8`) is taken off the balances
   (`+0x170`, `+0x178`). The stocks industry draws on are `+0x180` and
   `+0x188`: everything produced (ledger `+0xb0`, `+0xb8`).
6. The ledger is added into the empire's total.

## The empire's economic turn (empire slot 79, `0x673a20`)

After every planet's production (planet slot 21), the empire works out
its research, then for every planet: industry (planet slot 42, each
region's slot 71), gross product (planet slot 22), then taxes (planet slot
41) into the treasury. Note: the empire vtable at `0x926950` is two
entries off, like the area vtables; slot `n` is entry `n + 2`.

**Industry** (region slot 71, `0x6bfc30`) runs every industry area
against the stocks, which go down as each takes its share, so an earlier
region gets first call. Then it adds cement `(CementPerPop + CemprPop add)
× p × CemprPop mul` to the region's industry, adds `trunc(industry ×
(IndustryAUperOutput + CraftsMa add) × CraftsMa mul)` to the AU value at
`+0x68`, and pollution `industry × PollutionPerCementAU × Pollutio mul` to
`+0xd0`.

**Gross product** (planet slot 22, `0x69e0c0`), kept at planet `+0x34` as
an integer:

```
AU value
+ bio eaten × Bio Food Value
+ bio used by industry × Industrial Bio Value
+ bio stock left × Surplus Bio Value × BioHaSur mul × (1 - idle)
+ minerals eaten × Mineral Food Value
+ minerals used by industry × Industrial Mineral Value
+ mineral stock left × Surplus Mineral Value × MineSur mul × (1 - idle)
+ mAddGold add, when positive
then × mAddGold mul, at least 0, truncated
```

Each term counts only when its amount is above 0. Food eaten is valued
and so is the stock it came from: the stock is not reduced by what is
eaten. `idle` is planet `+0x48` from the staffing step: `(P - J) / P`
times the planet's tax rate plus its parent's (planet slot 40), when there
are at least as many people as jobs.

**Taxes** (planet slot 41, `0x6b4ab0`): `(gross product × tax rate +
planet +0x38 × tax rate) × gTaxColl mul` (with the `mTaxColl` entries),
truncated, go to the owner (`+0x30` and its slot 288). The tax rate is
colony `+0x80` (planet slot 39), set by the viceroy; see
[`government-unrest-research.md`](government-unrest-research.md), where
taxes are ported.

The planet turn (`0x699100`) then gives every population the share of
each need that was met: 1, or `(needed + shortage) / needed` when short.
Growth weights them by the race's `BioFood` and `MinFood` (see
[`population.md`](population.md)). The port does this from the ledger the
planet kept last turn. When both weights are 0, the original divides by
zero; the port takes the race as fed. No shipped race has both at 0.

## Planet spending (planet slot 45, `0x69be90`)

A first look only. Each turn the planet reads seven spending shares (planet
slot 250, `+0x3e8`, one 16-bit value per category, the planet economy
sliders set by order 6) and splits its budget across them (slot 363,
`+0x5ac`). Five categories are read back (slot 251), and categories 1 to 3
are capped together by the planet's available AU (slot 246). Research
spending ends up in colony `+0x1d0` (via slot 354, `+0x588`), which the
planet production step copies into ledger `+0x58`, and from there into the
empire's research points (empire `+0x110`) in the empire's economic turn.
The planet's spending is then taken from the owner (owner slot 288 with a
negative amount). Building queues (slots 283 to 285) are paid here too.

## Still open

- What changes region slot 10, region slot 47's pollution share and the
  colony value of planet slot 136.
- Planet `+0x38` (the sum of the children's slot 23), and the rest of the
  empire turn: slot 25 and how the treasury is spent. Tax rates are
  answered in
  [`government-unrest-research.md`](government-unrest-research.md).
- Planet spending in full (above), which research points depend on.
- The tag scopes passed to the modifier lookup (`0x667cb0`): planet,
  empire and race sources, and which areas pass "include inactive".
