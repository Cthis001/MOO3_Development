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

1. A short counter at `+0x78` (turns since the planet was struck) counts down. A planet
   nobody owns has no planet turn, so there it stands still.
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
| `+0xc0` pollution from people | `p × (PollutionPerPop + PolprPop add) × PolprPop mul`, where the sums also take the `Pollutio` entries: the list is not cleared after the mining gather (`original-bugs.md`, row 60; 7.4, 2026-12-17) |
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
  buildings (ported in pass 91).
- **Jobs** per area (area slot 32, `0x669880`): `PopulationReq` row 0 for
  its type plus `Employee` values from its buildings, worked out once
  (ported in pass 91).
- **Farm reach**: the farm check compares the race's climate class for
  the planet (planet sub-object slot 23) with `4 + BioHRing` add. Which race:
  that of the region's people ("Whose farm and mine" below).
- **Fertility level** (region slot 7) is the growth step's
  `FertilityLevel[density][class]` (1 when the region has no ecosystem).
  `FertilityEfficiency` is read at that level, so level 1 is Toxic.
- **Mineral level** (region slot 6, `0x6694d0`): planet minerals plus
  `MineralTerrainMod[species][terrain]`, 0 to 5; for a species past 20,
  the planet's minerals alone.
- **Region slot 10** is region `+0x40`, the region's infrastructure
  (pass 122, [`government-unrest-research.md`](government-unrest-research.md),
  government areas). **Region slot 47** (`0x6be9c0`) is `1 - v / 250`,
  with `v` the pollution left for each region (planet slot 124, colony
  `+0xc4`; see "Pollution" below). It is 0 in every sample.
- **Planet slot 136** (`0x698ba0`, pass 123) is colony `+0x1f8`, which
  planet slot 9 (`0x693430`) sets to -1 each turn; the first read fills it. With `u` the
  employed share (planet `+0x170`, the smaller of people and jobs, set by
  slot 31, over the people, slot 19) and `idle` planet `+0x48`: 1, unless
  `0 < u < 1`, when it is `2 - 1 / ((1 - idle - u) / u + 1)`, that is
  `2 - u / (1 - idle)`. A planet with fewer jobs than people works its
  areas harder. On a planet with a government area the first read is that
  area's, before slot 31, so the employed and idle are last turn's and the
  people this turn's (pass 168). On any other planet the first area at work
  reads it, after slot 31, so all three are this turn's (pass 176: a young
  colony in the autosaves fits exactly on three turns, and is 8% off with
  last turn's). Only the area efficiency (`0x669a70`) reads it in a turn. Saves keep it (the colony's fifth fixed value from
  `+0x1d8`): 1.04 to 1.21 on the sample capitals. Ported as
  `economy::colony_factor` and `working_factor`.
- **Unrest level** (region slot 2) is region `+0x1c`.
- **Race food record** (`0x6cadb0`): `BioFood` and `MinFood` as shares.

The port (`crates/moo3-sim/src/economy.rs`) runs this each turn.

### Whose race counts (pass 166)

A region keeps its people's species and race at `+0x18`/`+0x19` (0xff when
it is empty). The modifier lookup takes a flag that says whose
`racemodifiers` row to read. The lists, in order:

1. the area's buildings (`0x667cb0`), for an economy area;
2. the region's own list (region slot 41, `0x6c0160`); with the flag
   **clear**, also the row of the region's own people (`0x6cab60`), which
   an empty region does not have;
3. the planet's lists (planet slot 46, `0x6a1f20`);
4. the empire's lists (empire slot 46, `0x6763f0`); with the flag **set**,
   also the empire's own row.

| Asks with the flag | What |
|---|---|
| clear | Economy areas, growth, the unrest score (`0x6be820`) |
| set | A region's output per person (slots 19 and 71, `0x6bec50`, `0x6bfc30`) |

So people work an area as their own race does, and an area in an empty
region gets no race modifiers at all.

**An empire's picks are part of its race.** When a player joins
(`0x4adaf0`), `0x6c9410` makes a race record for the empire alone: a copy
of the race's row with the picks' modifiers added to it (`0x6cb5c0`). The
picks therefore go wherever the row goes. A colony's mines in an empty
region do not get a `MineEff` pick. In the autosaves such a colony mined
7.31, and the port gave 18.07 before this pass and 7.45 after it. The rest
of the gap is the region's infrastructure, which is 1.080 in the port and
1.070 in the save.

**Which species an area reads** (region slot 23, `0x6bf9f0`, over slot 24,
`0x6bf9c0`): the region's own. An empty region uses the planet's main
people (planet slot 170, `0x6958a0`, over `0x695b60`: the most numerous).
This sets the farm reach, the fertility, the farm terrain bonus and the
gravity. The mineral level is the exception: region slot 6 reads `+0x18`
itself, so an empty region has no terrain skill.

Food needs go by each region's own people, and so do the unrest from hunger
and the oppression they expect.

**Ported** as `economy::Local`, built by `homeworld::locals` for each
region that is not the owner's own people's. Left out:

- People as food: done since, see "Harvesters feeding" below.
- Another empire's picks: done since for races changed with CUSTOMIZE
  (`CustomRace::people`). The original gives every player's race a record of
  its own, numbered by slot + 4 (`0x6cb3a0`), so there two empires of one
  race are always two peoples; so they are in the port since protocol 45
  ([`breakaway.md`](breakaway.md)). A race's standard picks go with its people too, onto
  a planet another empire took (plan 9.6): until then the port gave them
  the bare row, and a Cynoid mine under a Nommo empire made 12 where the
  KLACKON game's saves have 14. Mines equal to the next save there went
  from 64 of 68 to 68 of 69.
- The AI's region score (`0x6bd690`) takes the region's species, or the
  asking empire's for an empty region. The port uses the owner's for all.

## Planet production and food (planet slot 21, `0x69daf0`)

The ledger lives on the colony object (planet `+0x15c`), starting at
`+0xd0`. Each turn, for a planet with a colony:

1. The ledger is cleared (`0x6b5e70`).
2. Harvesters feed on the planet's other peoples (below).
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

### Harvesters feeding (pass 168)

Species 5 (the Ithkul) eats people. Planet slot 21 counts the planet's
peoples by species and race (planet slot 175, `0x695b10`) and takes the
most numerous Harvester race there, `H` people strong (the first of
equals). Without Harvesters nothing happens.

If anyone else lives on the planet, up to `H / 10` are eaten, region by
region in order (region slot 70, `0x6bea20`), from every region that is
not that Harvester race's own:

- A people whose `FoodVal` (`v`, from `Racemod`) is under 0 is left alone.
- The region loses `e = min(its people, what is still to be eaten)`.
- The planet's food gains `v x e x 10`, and its minerals
  `(1 - v) x e x 10` when `v` is under 1.
- If people are left in the region, they get unrest of `2 x H` (cause 11),
  whether any of them were eaten this turn or not.

If no region gave anyone with `v` of 1 or more, every Harvester region on
the planet gets a flat 20 unrest (cause 12, "no Harvester food"). So
Harvesters living alone are always angry. In the autosaves that was the
whole 20 missing from the Ithkul empire's planets.

Ported as `moo3_sim::harvesters`, for planets with an owner.

## The empire's economic turn (empire slot 79, `0x673a20`)

After every planet's production (planet slot 21), the empire works out
its research, shares food and minerals between its planets ("Sharing food
and minerals" below), then for every planet: industry (planet slot 42, each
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

Each term counts only when its amount is above 0. The stock
here no longer holds what people ate: the second pass of the sharing took
the needs off. `idle` is planet `+0x48` from the staffing step: `(P - J) / P`
times the planet's tax rate plus its parent's (planet slot 40), when there
are at least as many people as jobs.

**Taxes** (planet slot 41, `0x6b4ab0`): `(gross product × tax rate +
planet +0x38 (its ports' trade, below) × tax rate) × gTaxColl mul` (with the `mTaxColl` entries),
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

Each turn a planet with a colony splits a budget across seven spending
categories and pays for them. The colony offsets below are from the
colony object (planet `+0x15c`); its ledger starts at `+0xd0`.

**The budget.**

| Slot | What | Value |
|---|---|---|
| 247 (`0x69f980`) | income cap | `min(planet +0x30, slot 248 + balance)` |
| 248 (`0x69f9f0`) | twice the gross product | `2 x planet slot 37 (+0x34)`, 0 without an owner |
| 246 (`0x69f940`) | money available | `slot 247 + balance` |
| 245 (`0x69f8f0`) | the budget to split | `slot 246 - slot 187 - slot 184` |
| 187 (`0x69a0f0`) | fixed costs | four 16-bit values at colony `+0xa0` to `+0xa6`, plus slot 132 (`0x6a0c80`, pollution clean-up: pollution / (1 + `PolluCln`) x planet `+0x28` x `mMaintAU`) |
| 184 (`0x6995a0`) | the gift to the empire | colony `+0xb0` when the flag at `+0xac` is set (see "Planet gifts" below) |

The balance is colony `+0x88`. Planet slot 288 (`0x69c870`) adds to it;
slot 45 ends by taking everything spent from it. A negative balance pays
interest: `0x6ad060` sets colony `+0x8c = balance x` the owner's rate
(empire slot 293) and adds it (pass 103; see "Debt interest" below).

**A planet funds itself.** A planet's tax recipient (`+0x1c`, used by slot
41) is the planet itself: the planet's set-up (`0x693500`) points it there.
So the tax a planet raises at its own rate goes to its own slot 288 (its
balance) and its own `+0x30`, which is this turn's income for slot 247.
The empire's treasury gets only the empire rate (see
[`government-unrest-research.md`](government-unrest-research.md)).
`+0x30` is zeroed by `0x6b44f0` and `0x6b5010`.

**The split** (slot 363, `0x69a410`). The shares are seven 16-bit values
at colony `+0x90` (slot 250), in thousandths, set by order 6. A new
colony (`0x6923c0`) starts with 80, 180, 180, 180, 80, 180 and 0; the
constants for categories 0 and 6 (`0x95f948`, `0x95f960`) are 0. With the
budget `B` (slot 245) above 0, category `k` (1 to 5) gets `B x share[k] /
1000` (unsigned, truncated); 0 and 6 come from two constants. Categories 1
to 3 are build queues (slots 283 to 285 measure what each still needs):
they are bought in the eight `OverDriveProd` price tiers (below) from the
planet's industry, and what a queue cannot use is set aside as unspent
("Money for the build queues" below). Category 4 is capped by slot 122's value, category 5 is research
and is set aside when slot 182 (research capacity) is 0. The function
returns the total; the unspent amounts go back to slot 45.

**Back in slot 45.** It reads the five amounts actually assigned (slot
251, colony `+0x9e`), caps categories 1 to 3 together by the money
available (slot 246), reissues smaller orders (slot 322) when a category
gets more than 10 below its share, pays the military and the build queues,
then buys research:

**Research** (slot 354, `0x69b540`, which calls slot 367, `0x6a1490`).
The research capacity `C` is slot 182: colony `+0x100`, that is ledger
`+0x30`, truncated. The money `M` is category 5. In tiers `t = 0, 1, ...`
(stopping at 7):

1. `p = OverDriveRsch[t][level]`, where the level is planet slot 368:
   `round(add sum of OverRsch)`, capped to the table's last row. At level
   0 the prices are 1, 2, 4, ..., 128 AU per point.
2. Spend `s = min(M, ceil(C x p))` (tier 7 takes all that is left).
3. Points bought: `min(C, trunc(s / p))`, where the division widens `s`
   from a 32-bit value shifted left by 16, so amounts of 65536 AU or more
   wrap (a quirk of the original).
4. `M -= s`.

So each tier sells up to the planet's research capacity, at doubling
prices.

**When.** Slot 45 runs for every planet near the end of empire slot 78
(`0x6777c0`, through `0x6b5270`), at the start of the turn right after
orders (the same pass moves task forces; see
[`ships-and-task-forces.md`](ships-and-task-forces.md)), so it works on last turn's income, gross product and research
capacity. Production and taxes come later, in aging. The turn's battles are
found and fought in between (`0x4d0a50`), so ships and orbitals finished now
are in them. The port spent after the battles, at the start of the ageing,
until network protocol 68; now `GameState::spend_budgets` runs with the
orders. Two things go with that order: the interest on a planet's debt, which
ends the planet's ageing, is not yet in the money it spends, and forced labour,
in the ageing, finds no room in an area finished this turn (its staffing,
area `+0x28`, is set before the queues run). The upkeep goes by the Heavy Foot
the last ageing left on the planet (`+0x28`). Counted on the long game's
saves, planets whose balance is exactly the original's went from 1,692 to
2,829 of 6,660.

**Ported** in `crates/moo3-sim/src/spending.rs`: the planet's balance and
income, the budget (slot 246, less the upkeep of slot 187, see "Planet
upkeep" below, and the gift of slot 184, see "Planet gifts"), the split, and
the research purchase. The build queues, pollution clean-up and category
4 (terraforming, capped at what finishing costs, rounded up; see
[`terraforming.md`](terraforming.md)) spend too. The empire's research points are what its planets bought, at least
0; the empire's research share (`+0x678`, set by an order, 0 at the
start) is not ported; `0x6775a0` (the additional research) and the
`AddReseE` adds (found ruins) are. The total goes to colony `+0x1d0` (ledger `+0x100`); production
carries it into the ledger the empire sums, and the empire's research
points (`+0x110`, empire slot 77, `0x673a20`) are that sum, less a share
(empire `+0x678`), plus `0x6775a0` and the `AddReseE` modifiers, at least
the constant at `0x92632c`.

**The capacity `0x6775a0` sells from** (empire `+0x118`) is the research
capacity (ledger `+0x30`) summed by slot 21 over sectors, systems and planets,
then cut to a whole number. A system's slot 21 (`tSystemImp`, `0x6db070`) adds
more than its planets: it also asks every region on its own list (`+0x70`,
saved as `System.references`) for its output (region slot 19). That list holds
the empire's regions on planets nobody owns, and regions it lost that never
came off it (`system::OldClaim`), which so count for the old holder as well as
the new. Only the capacity takes part: the points planets bought and the tiers
they sold are kept on planets. In four of the original's games on turns 201 to
251 the saved capacity is up to 150 (4%) above the sum over the empire's
planets, and what the listed regions make accounts for it. The New Orions, who
list hardly any, are never above. The port left them out until network protocol
137 (`homeworld::listed_research`). It works them out once all planets have
worked, where the original goes by empire, so a region that a later empire
owns counts with this turn's staffing instead of the last one's.

`OverDriveProd` and `OverDriveRsch` are the last two tables in
`DEATables`: columns are tiers (`1to1` to `8to1`), rows are achievement
levels (`Base`, then 1 to 4), read by `0x667d80` and `0x667e00`.

## Planet gifts (5.10)

A planet with money it does not need sends it to the treasury.

**How much** (planet slot 26, `0x6993b0`). Empire slot 26 (`0x6b4c10`)
runs it over the empire's planets at the end of slot 77, after the
research, and keeps the sum at empire `+0x330`: the finance ledger's
"Gifts from planets". It first sets the gift (colony `+0xb0`) to 0. Then,
when the grants that reached the planet last turn (slot 35, `+0x3c`) are
below 1 and its balance (`+0x88`) is over 1000, and unless it has no
industry area (slot 292 with `(3, 1)`) but room for an area (slot 270
with `(0, 1, 1)`: region slot 31 counting places zoned and not built and
taking a marked area as free, see "Pulling areas down"):

* `r` is `PlanetAIValues` `Gift2Emp` (`0x6427c0`, 10), rounded; the gift
  is the balance above `r` turns of income (slot 33, `+0x30`), if any;
* the planet needs its fixed costs (slot 187), the money for twice its
  research capacity (slot 366) and twice its industry (slot 364), that
  spending's clean-up (slot 130) and what finishing its terraforming
  costs (slot 122, rounded, at most 300);
* the gift is held to the balance above that need (0 when the need is not
  below the balance), and the planet keeps at least 1000.

The sums are 32-bit and unsigned. Slot 26 returns slot 185.

**What arrives** (slot 185, `0x6995d0`): the transfer (slot 184) less
`MoneyTransferInefficiency` row 0 (`0x686ba0(0)`) of it, rounded up
(`0x6f3bb0`), at least 0.

**When.** Slot 45 calls empire slot 294 (`0x67dde0`, empire `+0x32c`)
with slot 185 and takes slot 184 off the balance (slot 288). The budget
to split (slot 245) has already left it out. Slot 78 clears `+0x32c` before
the planets spend; slot 77 adds it to the treasury (slot 276) at its
end, just before slot 26 works out the next gifts.

**An empire's only colony** gets the whole grant every turn, so it sends
nothing until a second colony takes the grant
([`original-bugs.md`](../original-bugs.md), 237). With Planet Econ AI off the
split is skipped (`0x64f5bc`) and the shares stand; what an empty queue's
share would buy stays in the balance (`0x69a8e0` to `0x69a982`), so such a
planet can save without end
([plan and counts](../plans/lone-colony-savings.md)).

**Order 101** (`tPlanet` slot 1 case `0x65`, sent by the planet screen)
sets colony `+0xac`. On a change it moves the ledger (empire slot 295,
`0x67ddf0`, `+0x330`) by the gift, up when turned on and down when turned
off. The ledger counts what arrives, but the order moves it by the whole
gift ([`original-bugs.md`](../original-bugs.md), 83). Nothing in the AI
sends order 101: only the planet screen (`0x578540`) reads `+0xac`,
through slot 186.

**In the port:** `gifts::{plan, received, room}`; the transfer is
`Budget::transfer`, taken in `spending::spend` and left out of
`spending::to_split`; `homeworld::plan_gifts` runs at the end of
`homeworld::produce`, and the treasury takes the gifts with the taxes.
`Command::SetGift` (tag 86) is order 101. The save import reads `+0xac` and
`+0xb0`.

**Checked** (plan 9.65) on the KLACKON game's saves of turns 196 to 200.
The original's own saved figures satisfy the rule on all 172 KLACKON planet
turns and on all but 1 of 1,608 of the computers'. The port's gifts there
were still about six times too high (147,849 against 22,896 at turn 199 to
200), because the system tax went to the wrong planet: see "The system's
recipient" in [`government-unrest-research.md`](government-unrest-research.md).
A planet that lost it had less income, and the rule leaves a planet 10
turns of income, so its gift jumped. With that fixed the sums are 38,818,
24,810, 31,464 and 42,414 against the saves' 23,614, 20,148, 20,523 and
22,896. With the Heavy Foot, the senate's laws and the labourers in
government areas put right they are 36,097, 25,974, 31,808 and 30,468, and
with the capital's push along off-road links 27,130, 19,085, 22,910 and
24,917. What is left comes from incomes still off, mostly by the forced
labour's dice, which the rule multiplies by 10.

## Pulling areas down (5.10)

An area is pulled down in two steps: an order marks it, and the planet
pulls one marked thing down a turn when it spends.

**The marks.** Order 2 (`tPlanet` slot 1 case 2) sets area `+0xd` to the
order's flag and `+0x30` to 0. Order 103 (case `0x67`, sent by the area panel when the
player picks another kind for a built area) sets `+0x30` to the new kind
and `+0xd` to 1. Both find the area by region (planet slot `0x1c0`) and
slot (region slot 33, `0x6bc980`); an empty slot is read through
([`original-bugs.md`](../original-bugs.md), "Fixed rather than kept").
`+0x30` is never set by the area's constructor (`0x667ae0`), so the
saves hold stray values there; it is read only with `+0xd` set. Region slot 31 (`0x6bc6e0`) with its third value
set counts a marked area as room; slot 36 (`0x6c1410`) with 0 leaves it
out of the count of a kind.

**The step** (`0x6a4580`, from slot 45 after the money available is
worked out and before slot 322 scraps). It goes a place at a time: all
that is marked in one of the system's list, the colony's (`+0xb4`), a
region's own (region slot 39) or one area goes together. With every
region the owner's, the place with the fewest jobs goes: the marked
buildings' `Employee` (`0x6a4410`; building `+0x1e`, slot 10), or for a
marked area the kind's jobs and all its buildings' (area slot 32). Only
regions below Revolt count, and only fewer than 1000000 jobs; the first
wins a tie. A region's own buildings are picked without lowering the bar
(the fewest is written to a copy), so a later place can still win with
more jobs. Otherwise the colony's and the system's marked buildings go
first if they cost anything (`0x6a44d0`); then only the owner's regions
below Revolt count, and the thing worth the most goes: its buildings'
`Cost`, plus for a marked area its kind's `BaseCost` (slot 42,
`0x667d40`), times the scrap rate.

The scrap rate is `UnitValues` `CostandValue` `ScrapVal` row 0 (0.5,
at `0x9c5cd0`, loaded by `0x563bc0`) times the `ScrapVal` multipliers of what goes (the
planet's, or the area's, which have its region's unrest state: 0.75 to
0 from Unrest1 to Subjugated; a senate law's 1.15). A marked area pays its marked buildings' `Cost` (area slot 21)
and `BaseCost` times the rate, truncated, into the balance; region slot
29 (`0x6bc8e0`) removes it (the second general area moves up) and frees
the built place zoned for it (planet slot 213, `0x6adde0` with 2). A
kind in `+0x30` is zoned in a free place for the same region (slot 212,
`0x6adc50`: order 62 action 0, sent without an issuer, so asked for).

**Marking buildings.** The planet screen's REMOVE THIS ITEM (`0x57ffe0`)
works by the picked line's kind (`+0x50`, table `0x911a84`): 0 a building
(`0x57f2e0`, orders `0x19` to `0x1b`), 1 an area (`0x57f430`, order 2),
2 a region's heading (nothing), 3 a zoned place, 4 an item of the
improvement queue (its `+0x28` flag turned over). Any building can be
marked. The orders carry the building's tag, the flag, the region and the
slot, and `0x6a6260` turns the flag of the first building of that tag
that does not have it yet. `0x57f2e0` sends order 27 for region 0 and
order 26 for slot 0, though both count from 0, so in the original a
building in the first region is looked for on the planet and one in a
region's first area among the region's own: nothing happens. The port
sends the right order.

**In the port:** `Region::marked` (`+0xd` with `+0x30`),
`Planet::condemned` (`+0x1e`, imported), `Command::MarkBuilding` (tag 105,
orders 25 to 27),
`demolition::{mark, replace, turn}`, `Command::MarkArea` (tag 87, order
2) and `Command::ReplaceArea` (tag 88, order 103). The step runs before
scrapping, and what it pays joins the balance after the budget is
split. Differences: the system's own buildings cannot be marked (no order
does it in the original either); the new place is zoned at once where the original sends order
62 for the next orders; an area's `ScrapVal` multipliers are the
planet's times its region's state's. Every area removed now frees its
built place (`planet_buildings::remove_area`, also used by scrapping
and bombardment).

## Money for the build queues (pass 173)

The end of slot 363 gives each queue only the money it can use. It starts
from the shares' amounts and the points each queue still needs (`0x6653f0`:
cost less progress over its items), and walks the eight price tiers:

1. A queue that needs nothing more gives up its money. Stop when no money
   or no need is left.
2. The tier sells `n = min(industry, all needs)` points; tier 7 sells all
   that is needed.
3. The plain cost is `price x n`. Building pollutes, so each AU past what
   the planet still absorbs (`0x6a02c0`) costs `f` AU (`0x6a0010`, below).
4. When the money covers that, the tier is bought. Otherwise the money is
   turned back into plain cost, and `n` is that over the price.
5. Slot `0x314` (`0x69b9c0`) shares the points among the queues by the
   lesser of their money and what their need would cost, never past the
   need. It shares the cost and the plain cost by the points, never past
   the money.

A queue is given its plain cost only; the clean-up part is left for slot
45 to pay. Slot `0x314` is the sharing the port already had, with a cap
for each queue.

**Ported** as `spending::build_money`.

**What a queue needs is capped at its money** (plan 9.65, `0x69a72f` to
`0x69a78d`). Before the first tier each queue's need is made the lesser of
its points and its AU. The port left this out, so a queue with a big need
and little money drew points paid for by the others: a planetary queue
beside a warship got about half its points. With it KLACKON's planetary
queues agree with the save in 46 of 78 cases (37 before).

## Pollution (pass 173)

Pollution is people's plus mining's, plus what was left over, plus what
building makes, less what the planet absorbs; at least 0 (`0x6a03f0`):

```
level(spend) = people (+0x190) + mining (+0x198) + left over (+0xc8)
             + spend x per_unit - absorbed (+0x1a8)
per_unit     = PollutionPerCementAU x Pollutio multipliers   (0x69fef0; 0 counts as 1)
cost(spend)  = ceil(level / (1 + PolluCln) x HFoG x mMaintAU)  (slot 127, 0x6a0570)
f            = 1 + per_unit / (1 + PolluCln) x HFoG x mMaintAU  (0x6a0010)
```

* **Fixed costs** (slot 187) hold `cost(0)` (slot 132).
* **Slot 45** pays `cost(what the three queues got)` after the upkeep and
  before clearing specials. Paid in full, nothing is left over. Otherwise
  the share not paid for stays at `+0xc8`, rounded up, and `+0xc4` is that
  over the planet's regions, cut.
* **What is left over** slows every area of the planet by `1 - +0xc4 / 250`
  (region slot 47), counts in the next turn's level, and raises the
  governor's goal for `PolluAbs`, `PolluCln` and `Pollutio`
  ([`planet-governor.md`](planet-governor.md)).
* **The land score** loses up to 50 when the money does not cover it
  ([`ai.md`](ai.md)).

**Ported** in `crates/moo3-sim/src/pollution.rs`, with the import of both
saved counts. Every planet in the autosaves absorbs more than its people
and mines make and has nothing left over, so the samples test the price
of building and not the leftovers.

**Against the autosaves.** With this and the queues' needs, planets spend
much closer to the original: the New Orions' capital spends 3,770 AU on
turn 9 against 3,758 in the save (5,544 before), and the average gap in a
planet's shares went from 138 to 65 thousandths. The shares match exactly
on 11 of 47 planet turns, as before.

## Military grants (`0x633990`)

The empire's budget item 1. The last thing the update after the orders
(empire slot 78, `0x6777c0`) does, once all its planets have spent their
own money (slot 45), is to spend it on their military queues. It needs the
empire's AI object and its military ministry, which a person's empire has
too, and does nothing at 0. The money left at the end goes back into the
treasury, before slot 77 notes what the treasury starts with.

**Who is helped.** Slot 45 puts a planet on the list when its own points
left something in its military queue and its industry is at least 1. The
entry holds:

* the points each price tier can still sell: the industry less what the
  planet bought in that tier; the last tier has no limit. A planet that
  spent nothing on building has its industry in all eight.
* what may be built before clean-up counts (`+8`), and `f` from there
  (`+0x10`, `0x6a0010`). The first is meant to be the pollution the planet
  still absorbs after its own building, but `0x6a03f0` sets the pollution to
  0 (`0x6a04d8`) before it subtracts, so it is all the planet absorbs, or 0
  with anything left to clean, and it is read as AU
  ([`original-bugs.md`](../original-bugs.md), 128).

**What points cost.** `money = ceil(points x OverDriveProd[tier][level])`,
where `level` is the empire's `OverProd` adds, rounded (empire slot 213).
What the planet absorbs is used up first; past it, money counts `f` times.

**The order.** Each planet starts in the first tier it can still buy in.
Within a tier the biggest industry comes first. For tiers 0 to 6:

1. Planets whose first item both the tier and the money can finish, or
   whose first item has had points for five turns, are drawn evenly until
   none is left, and each buys what its first item needs. This repeats
   while it finds any (at most 10,000 times).
2. Then each planet in turn buys what the tier can still sell it, for its
   whole queue, and moves to the end of the next tier.

In the last tier each planet buys one item at a time in turn, for three
tries a planet. When the money does not reach, what there is buys
`round(money / price)` points and that is the end. In step 2 money that is
exactly enough counts as too little. The division (`0x6f4850`) shifts the
money in 32 bits, so from 32,768 AU it may come out below 0, which the
queue reads as no limit ([`original-bugs.md`](../original-bugs.md), 132).

The points go in through `0x665470` with its last argument 0, which does
not count as a turn of building. An item on its first turn is therefore
held one point short, and is paid for in full
([`original-bugs.md`](../original-bugs.md), 129).

**Ported** as `military_grants::spend`, called at the end of
`homeworld::spend_budgets`. Until then the port took the money and bought
nothing.

**Against the autosaves** (70 turn pairs of one game, turns 30 to 100): the
points put into the front item of each military queue, port over original,
for items the port and the original both have.

| Turns | Computer, before | after | Person, before | after |
|---|---|---|---|---|
| 30 to 39 | 0.915 | 1.011 | 0.910 | 1.022 |
| 40 to 59 | 0.898 | 0.997 | 0.861 | 1.004 |
| 60 to 79 | 0.865 | 0.992 | 0.877 | 1.036 |
| 80 to 100 | 0.883 | 1.012 | 0.788 | 1.036 |

Which planets are helped on one turn is dice: one turn played 13 times in
the original and 60 times in the port finishes the same items about as often
([plan](../plans/turn-101-military-grants.md)).

## Planet upkeep (pass 171)

Planet slot 321 (`0x6a9780`) works out what the planet pays to keep up
what stands on it, as seven 16-bit counts at colony `+0x9e` to `+0xaa`,
one for each spending category. It runs in the planet's turn, again in
slot 45 after the split, and the saves hold figures that count what was
finished that turn. The rates are `CostandValue`'s `Maint` column
([`ai.md`](ai.md), "Maintenance"); buildings' is 0.05.

| Category | What | Rounding |
|---|---|---|
| 1 military, 2 planetary, 3 improvements | the planet's own buildings, by kind (building slot 13: 0 is category 1, 1 is 2, 2 is 3): the sum of their `Cost` × rate | cut |
| the same | each region's buildings (region slot 46, `0x6bfa10`) | rounded |
| 3 | each economy area (area slot 19, `0x66a430`): its `BaseCost` × rate, and its buildings' `Cost` × rate | each rounded |
| 3 | 8 for each robot on the planet or in its areas (`FLUbasevals` `Maintenance`); the shipped game makes none | |
| 1 | the planet's orbital ships, and on the system's main planet the system ships: half their price × the rate for ships in service (`0x4626b0`) | each cut |
| 1 to 3 | on the system's main planet, the system's own buildings | cut |
| 4 | terraforming's money estimate (slot `0x1e4`, [`terraforming.md`](terraforming.md)) | cut |

Each count is then multiplied by the planet's `+0x28` and its `mMaintAU`
multipliers, and cut. `+0x28` is the owner's Heavy Foot of Government,
below.

Slot 45 splits the money available less slot 187, the sum of categories 1
to 4 and pollution clean-up. It then pays categories 1 to 3 as far as the
money goes; what is left pays clean-up, then clearing specials, and
category 4's part joins terraforming's money. When a category gets more
than 10 less than its upkeep, slot `0x508` (`0x6aa1a0`) scraps things to
make up for it (below).

**Ported** as `upkeep::planet_upkeep` and `fleet::garrison_upkeep`, with
the import of the saved counts and of planets' orbitals. Each orbital keeps
its planet (`fleet::Ship::orbit`, from the queue that built it or the save), which
pays for it, is guarded by it against an attack from orbit and counts it when the
computer orders more (plan 9.7).
Not ported: robots, and system buildings apart
from the planet's. Against the autosaves the port's counts match exactly on
27 of the 44 planet turns that have any. The rest differ where the port
finished another building that turn than the original did.

**Category 4's cap** (2026-12-26). Clearing specials costs at most a twentieth
of the planet's income (`0x6acb50`), its taxes `+0x30` and its last grant. In the
figures kept at the end of a turn the taxes count as 0: slot 44 (`0x699100`)
has cleared them (`0x6b5010`) and the new ones come later, so only the grant
counts. With this the kept upkeep matches in 5,716 of the long game's 6,660
planet turns, from 5,483; two runs of the port with other dice agree in 5,999.

## What spaceports make (pass 175)

A spaceport earns in two ways: local travel, which goes into the planet's
gross product, and trade with other ports, which the planet keeps apart at
`+0x38` and pays taxes on beside it.

**When.** In the ageing step (`0x4ac190`): the empires' staffing, the
empires' planets' turns, then every star's slot 64 (`0x403a90`), then the
empires' economies (slot 77). A port's own step is area slot 33
(`0x66ee80`), with the staffing, so it reads the people from before they
grow.

**Worth** (`0x66f0a0`, kept at `+0x40`):

```
worth = people x (1 - total tax rate) x 3 (BaseEfficiency)
```

With fewer people than the port's `Employed` (0.33), `BaseEfficiency` is
also times people / `Required` (2). The total tax rate is the planet's, the
system's and the empire's (planet slot 40). The function then works out the
efficiency the way every area does (`0x669a70`: `SPortEff`, infrastructure,
gravity, unrest, pollution, the colony factor), but into a temporary it
throws away. So `SPortEff`, which governments and buildings change, does
nothing (`docs/original-bugs.md`, row 52). The saves agree: the New Orions'
capital has infrastructure 1.11 and its ports an efficiency of exactly 3.
The efficiency a save keeps (`+0x3c`) is the shrunk one: 0 with nobody left,
and under 0.495 with too few people for the jobs.

**Local travel** (slot 29, `0x66f280`): `trunc(worth x Commuter Trade)`
(2) goes into the region's AU value (`+0x68`).

**Range** (slot 18, `0x66efa0`): `(BaseCapacity 1 + SPortCap add) x
SPortCap mul x staffing`, truncated. 0 trades with nobody, 1 within the
system, and each one more a jump further, up to 4. So a planet with too
few people for its jobs has no trade.

**Lists.** An entry is a worth, an empire (the region's), a species (its
people's) and whether the system is blockaded (system `+0x8c`); entries
alike in empire and species are added together.

* A planet (slot 239, `0x69e6d0`, colony `+0x210`) has five lists, for its
  system and 1 to 4 jumps, and puts a port in every one it reaches.
* A star (slot 33, `0x6d5250`, `+0xa4`) has five too, and puts a port in
  the first and in the furthest it reaches.

Making a game runs the staffing twice without emptying the planets' lists,
so the turn 1 save lists every port's worth twice. It earns nothing by it:
the planet takes its own worth out again, and it has nobody to sell to.

**From afar** (star slot 64, `0x6d4e40`). The star walks outward over its
links (`+0x48`: lanes, off-road links and wormholes, each asked for its far
end by its slot 16), at most 4 jumps. From each star `d` jumps
away it takes the ports that reach `d` or further, leaving out blockaded
ones, into its own list for `d` (`+0xe0`). Two oddities, both kept:

* Each entry is put in, and then added again to the first one like it. So
  everything from another system counts twice (row 53).
* How far it walks is one more than its highest list with anything in it,
  but it looks at the first four lists only. A star whose ports all have a
  range of 5 or more finds nothing but its own system's list, and walks one
  jump (row 54).

**Trade** (planet slot 361, `0x69e7f0`). For each distance, from 4 jumps
to the system, and each of the planet's entries `g`:

```
demand = sum over the others o of o's worth
         x 1                                same empire and species
         x SameCivDiffSpecies (1.5)         same empire
         x DiffCivSameSpecies (1.5) x rel   same species
         x DiffCivDiffSpecies (2) x rel     neither
trade += trunc(sum over g of sqrt(demand) x g's worth x rate)
```

`rel` is the two empires' trade multiplier (`+0x170`, 1 without a record).
Sanctions and embargoes lower it, but it is always 1 here: it is reset
before the turn's orders, and the relations set it again only after planets
have traded (row 99, see [`diplomacy.md`](diplomacy.md)). The
rate is `System Trade` (1) within the system, where the planet's own worth
is taken out of the others first, and `InterstellarTrade` (0.5) x
`PortDistanceDiminish` further away. It always reads that table's row 4
(0.5, 0.25, 0.125, 0.0625), though the table has twelve (row 55).

The planet's slot then gives each port its share (`0x66f3a0`), which is
only shown.

**Taxes.** The planet and the system tax `+0x38` with the gross product
(slot 41). The empire taxes the two sums (slots 22 and 23) one after the
other, each rounded.

**Against the saves.** Only the New Orions' capital has ports there, five
of them. Their worth, efficiency and local travel fit in every save, and
with no other port in reach the trade is 0, as saved. So the trade between
planets is read from the code and not yet seen in a save. In the turns from
the autosaves the New Orions gained the 5 to 6 AU a turn they were short,
and one more of their treasuries is exact. Since then late saves have shown
it: planets' trade comes out to the unit wherever the ports in reach are the
same, once wormholes count (protocol 138,
[figures](../plans/late-empire-figures.md)).

**In the port:** `spaceports::{worth, trade}`, `economy::ports` and
`homeworld::produce`. `Ledger::trade` is planet `+0x38`, read from saves
too. The finance adviser counts it in its net. A
blockaded system's ports are left off what reaches others (below).

## Blockades (plan 9.2)

A system (one empire's planets at a star) has a blockade mark at `+0x8c`.
It lasts one turn; a battle has to set it again.

| When | What | Where |
|---|---|---|
| After the orders, before the moves | Cleared, once the system's planets have spent | system slot 45, `0x6da450` |
| Space combat | Set (slot 112, `0x6db230`) for every empire of the side that lost, or of both sides when the missions called the battle off | battle results, `0x468970` |
| Ageing, with the staffing | The ports' entries note it | `0x66ee80` |
| Ageing, the system's turn | Lifted unless a hostile empire (`0x5be180`) has a system ship there, or a task force not on an expedition; those an empire before it used up by landing no longer count | system slot 44, `0x6da280` |
| Ageing, after that | Sharing (`0x65cb60`) and migration (`0x6b85b0`) read it | |

A battle with no winner is one of two kinds, told apart by the result's
`+0x0d` (the combat's `+0x1b5`): time ran out (`SBDraw`, no blockade), or the
missions called it off (`SBNoFight`, both sides blockaded). It is not about
ships lost, as the port had it. A side with nothing in the battle has lost at
the first look (`0x544d10`), so a fleet that waits over planets it does not
assault blockades them every turn without a shot.

The planet governor's scrapping of farms and mines (`0x643e30`,
[`planet-governor.md`](planet-governor.md)) reads the mark too, and so does
the PLANETS screen's Blockaded filter (`0x4ce2c0`): own planets in a
blockaded system.

**The order of the empires** (2026-12-30). Step 14 runs each empire's whole turn
(`0x6736f0`) before the next one's: its systems, its landings (`0x49c6c0`), then the task forces left with no ship go
(`0x6c3060`). So a colony ship that lands this turn is gone when the empires after its owner look for a
blockade, and still there for those before. The port looked at every blockade before any landing, and young
colonies at that star starved one turn more than in the original. In the saves of 13 games the original lifted
nearly every such blockade by an empire of a lower number and kept nearly every one by a higher (three of
about thirty go the other way, not traced). Until network protocol 119: `PastRules::landed_blockade`.

**In the port:** `moo3_sim::blockade`, `StarSystem::blockaded` (read from
saves, hashed only when set) and `BattleRecord::called_off`. A battle one side
has nothing for, or the missions call off, now gives a record and its reports.
Against the long game, one turn at a time, 80 of 101 blockades come out the
same and 25 are extra. Of the 21 missed, 8 are of an empire with no planet at the
star, which the port does not keep and nothing would read; the rest follow from fleets that moved or fought differently that turn.


## Scrapping what cannot be paid for (pass 174)

Slot 45 does this before it spends anything, with the upkeep just worked
out. The money for categories 1 to 3 is what the planet has (slot 246),
between 0 and their sum. Category 3 is paid first, then 2, then 1. Where
a category gets more than 10 too little, planet slot 322 (`0x6aa1a0`;
Ghidra splits the function at `0x6aa2a0`) is called with the category and
its money. The shortfall `S` is the category's upkeep less that money.

**One thing.** Each thing that comes up, costing `u` a turn, is kept or
scrapped on a roll:

```
paid = S < u ? trunc(100 x (u - S) / u) : 0
scrap when paid + 2 x ability < rng[0, 100)
S -= u, whether it was scrapped or not
```

`ability` (0 to 10) is that of the leader in the planet's job (`+0x20`).
The planet's AI, which a person's planets have too, fills the job with a
plain leader on its first turn (`0x6524b0`, order 83). The job's kind is
7, `0x15` or `0x17` (`0x693690`), all of class 6, so it reads the
`HallsofPower` table ([`leaders.md`](leaders.md)). In the autosaves all
92 planets with a leader have the ability the port works out.

**The order**, while `S` is above 0:

1. Robots in areas of the category, then for category 3 the planet's
   (the shipped game makes none).
2. Category 1: the planet's orbitals, then on the system's main planet the
   system ships, each drawn evenly from those left. `u` is half the price
   x the rate, rounded up. Nothing is paid back. `0x97a10d` turns this
   step off along with their upkeep.
3. The category's buildings (slot `0x510`, `0x6abb90`): the system's on
   its main planet, the planet's own, the regions', and for category 3
   everything in an area. `u` is `Cost` x rate x `mMaintAU` x `+0x28`,
   rounded up. The cheapest one above `S` is rolled for, and that is all.
   If none is above `S`, the dearest goes first, then the next, until `S`
   is used up. Seats of government are not spared.
4. Category 3: the areas (slot `0x514`, `0x6ac530`), by kind: recreation,
   spaceports, research, government, military, mines, industry, farms
   (`0x6aa060`; `u` from `BaseCost`). All eight kinds are category 3
   (`0x925410`).

What went is then removed (slot `0x4ec`, `0x6a5760`), and the local
person is told once for each category: `EconDevMaintScrap` for 3,
`SecurityMaintScrap` for 1. For 2 it asks for `PlanetMaintScrap`, which
the sheet does not have (it has `SocialMaintScrap`), so nothing is told
(`docs/original-bugs.md`, row 51). In version 1.3 the port asks for the
sheet's own.

**When.** Planet slot 45 runs in the empire's step after the orders (slot
78, through `0x6b5270`), not in the ageing step. Making a game only ages
the galaxy, so nothing is spent or scrapped then. The port does both
steps in that order (`GameState::spend_budgets`), and skips scrapping while a game is made:
planets have no money yet, and would lose most of what they start with.

**Ported** as `scrapping::scrap`. The leader is kept as the original keeps him
(`Planet::leader`, plan 9.7): made on the planet's first turn, read from saves, and
gone when its owner loses it (`0x693690`).
No planet turn compared with the autosaves is short enough to scrap, and 200
turns with five computer empires reported none either, so this is checked
by tests and the decompiled code only.

## The Heavy Foot of Government (pass 172)

Empire slot 352 (`0x6745a0`) works it out in the empire's turn (slot 44)
and keeps it at `+0x28`; slot 43 copies it to the empire's planets and
slot 74 to its systems. Saves hold it. With `P` the people on the empire's
planets (slot 19 with 0) and `n` the systems in its list (each system's
slot 53, `0x6dc530`, adds the system itself, not its planets):

```
crowd = P / n > 16 ? fourth root(P / n / 16) - 1 : 0
wide  = n > 4 ? sqrt(n / 4) : 1
foot  = (crowd * wide + 0.01 * HFofGovt additions) * HFofGovt multipliers + 1
```

held between 0.01 and 50. 16 and 4 are `HFOGDivisors` in
`GovernModifiers.txt` (`0x95c148`, `0x95c150`; the second row is `Stars`).
So an empire pays more only once its systems are crowded, and size alone
costs nothing. A system the empire has lost stays in its list, without
planets, and still counts. A last term, -0.01 times empire `+0x658`
(accounts `+0x80`), is left out of the port: slot 330 (`0x6744a0`) sets it
only for an empire of more than 5 planets with robot labourers (slot
`0x41c` with 1), and the shipped game makes none.

It multiplies building prices (`0x664a70`, after `mBuildAU`), a planet's
upkeep (after `mMaintAU`), a spy's upkeep (`0x6ccc50`), the spy office's
item 1 (`0x6890f0`), robots' upkeep (slot 336, none made) and pollution
clean-up.

**Ported** as `upkeep::heavy_foot` and `Empire::heavy_foot`.
`Empire::effects` hands it out as a multiplier on `mBuildAU` and
`mMaintAU`. In pass 176 it was exact on 38 of 40 early empire turns, but
nearly all of those are 1 whatever `n` counts, so they did not show that
the port counted planets. On turns 196 to 200 of the KLACKON game (plan
9.65) it now matches the save to 0.0002 for ten of eleven empires (on turn
197 the New Orions are 0.011 off); before, for none (KLACKON 1.3281, now
1.7965 as saved). Two
things were wrong: `n`, and the senate's laws, whose `HFofGovt *= 0.95`
the original never applies (original bug 125).

Variaiale, an empire that broke away, was the eleventh (saved at 1.3741, the
port gave 1.3214). A breakaway copies the old empire's research records
(`0x4af090`, `0x4af3a0`) but never runs the end of `0x55ec90`, which puts a
finished technology's effects on the empire's list. So it knows its
technologies and has none of their effects: its saved list is empty
(original bug 130). The port does the same, and the import keeps only the
effects on the saved list.

## What a finished building does in its first turn (pass 176)

The step after the orders (`0x4ac530`) fills every empire's modifier
lists (slot 47), then spends and finishes what was paid for (slot 78,
planet slot 45). The ageing step (`0x4ac190`) then clears and fills the
lists again (slot 49) before production. So the spending goes by the old
lists, and an area or building finished this turn already counts in this
turn's output, upkeep and government areas. Ported as
`homeworld::spend` with the orders, then `homeworld::produce` with fresh
lists.

With that, and the other corrections of pass 176 (labourers and events
from saves, the moon's farms, the work factor of colonies, the starting
tax rate), 35 of 52 planet turns in the autosaves match in every figure
(21 before), and 23 of 40 treasuries (19 before). What is left is mostly
dice: new labourers, new events and the governors' picks of what to build.

## Building economy areas (pass 60)

A planet's build queues are, in the order planet spending pays them
(pass 98: `0x69a410` measures colony `+0x18`, `+0x34` and `+0x50` for
categories 1, 2 and 3, and `0x69be90` hands the points out to slots
283, 285 and 284 in that order): the military queue (`+0x18`: ships,
ground units and `PlanSecu`/`SystSecu` buildings), the planetary queue
(`+0x34`: `PlanPlan` buildings) and the improvement queue (`+0x50`: new
economy areas, item type 2, and `PlanEcon`, `SystEcon` and `SystSoci`
buildings). Which queue a building goes in is its class's (`0x666720`;
any other class has none). Before pass 98 the port paid category 1 to
the improvement queue, 2 to ships and 3 to a separate ground unit queue.

**Ordering an area.** Queue item type 2 is keyed by the area code, 1
farm (BioHarvest) to 8 spaceport; `0x667940` maps the `DEA...` tags to
codes. The cost (`0x664a70`, type 2) is `BaseCost` (`0x667d50`, the
table at `0x959920`, so `BaseCost[code - 1]`) plus the owner's `mBuildAU`
additions, times its multipliers, each step at least 0, truncated; 0
falls back to `BaseCost` rounded. (Until pass 171 the port took the
spaceport's cost as never loaded, and so 0; it is loaded, at `0x959940`.)
An area takes at least 2 turns. The queue fills the way the ship queue does
(`0x665470`).

**Where it goes.** A finished type 2 item goes to AI planet slot 3
(`0x651f90`): byte 3 of its placement code says where (1 a region's
area, 2 a region, 3 the planet, 4 `FLUBot`/`GCResrv`, 5 a ground unit).
For an area with no region yet, or whose region has no room, it asks
`0x6517e0`, which calls `0x651800(kind, requests, out)`, then adds the
area through region slot `0x70` (`0x6bc870`, `Areas::add` in the port).
`0x667200` then marks the AI's matching request done.

`0x651800` walks the planet's regions the owner holds that have room
(region slot `0x7c`, `0x6bc6e0`: the spaceport slot for a spaceport,
else two general slots less filled ones and, when asked, the region's
pending requests). A spaceport also needs empire slot `0x360`
(`0x676580`: the `SpcePort` modifier above 0, which the Space Port
technology sets) and region people at least the spaceport's
`Required` row of `PopulationReq` (`0x6696a0(8)`; 2 in the shipped
file). A farm also needs
region slot `0xd4` (`0x6c04e0`, farms reaching the planet's climate). The
best score from `0x64fa40` above -10000 wins, the first on a tie.

**The score** (`0x64fa40`). It starts at `BaseValue` from
`AITables.txt`'s `AIPlanetPlacementLotteryWeights` (Region column, 100;
loaded by `0x61b910`). It reads the region's population (slot `0x2c`), its
limit for the owner's race (slot `0x3c`), the food and minerals a full
farm and mine would give there (`0x66b0c0`, `0x66e080`: capacity with
`BioHaCap`/`MineCap`, times efficiency, without the job share), how many
government and recreation areas it has (slot `0x90`), and the region's
modifiers (slot `0xa8`, `0x6c01c0`: the region's two lists, then the
planet's) in six groups, each summing its additions and multiplying its
multipliers: industry (`ManufCap`, `ManufEff`, `ManuCapB`, `CraftsMa`),
research (`ReseaCap`, `ReseaEff`), recreation (`RecCap`, `RecEff`),
government (`GovCap`, `GovEff`, `CorrCap`), military (`MilCap`, `MilEff`)
and spaceport (`SPortCap`, `SPortEff`). Then, by kind:

| Kind | Food `F`, minerals `M` | Extra | Own group | Other groups |
|---|---|---|---|---|
| Farm | `-M²`; `+F² + F`, or -50 when `F² < 1` | | none | the five but spaceport |
| Mine | `-F²`; `+M² + M`, or -50 when `M² < 1` | | none | the five but spaceport |
| Industry, research | `-F - M` | | its own | the other four |
| Government | `-F - M` | -100 with one already | government | the other four |
| Military | `-F - M` | + the region's unrest | military | the other four |
| Recreation | `-F - M` | | recreation and spaceport | the other four |
| Spaceport | `-F - M` | `+2 × IncrementSize` with a recreation area, else `-IncrementSize`; `+ IncrementSize × people / limit` | recreation and spaceport | the other four |

`IncrementSize` is the Region column's (10). Finally, with the own
group's sum `a` and product `p`, and the other groups' sum `b` and
product `q`: `+20a`, `-10b`; `+20p²` when `p > 1`, `-(60 - 40p²)` when
`p < 1`; `-10q` when `q > 1`, `+(10 - 5q)` when `q < 1`. (The decompiler
lost the operands of the subtractions, `0x6f43f0`; they come from the
disassembly.)

**Whose farm and mine** (2026-12-26, read in the disassembly). The species is
that of the region's people (region slot `0x60`, `0x6bf9c0`), in an empty
region the planet's most numerous (planet slot `0x2a8`): fertility, the farm's
terrain bonus, the skill with minerals (in an empty region too) and gravity
go by it. The modifiers are not theirs alone. The owner's race row counts
for both (all four calls to empire slot 46, `0x6763f0`, pass 1). The people's
row counts on top of it for the farm (`0x66b166`, `0x66afdb`), never for the mine. So
where the owner's own people live, their row counts twice for the farm.
Real output does neither ("Whose race counts" above). Of the lists, both read region slot
`0xa8` and the empire's own: not the region's list at `+0x70`, nor the planet's and the
system's at `+0x50`. The port reads its region and planet lists here still; what the
objects at region `+0x50`/`+0x54` and planet `+0x130` hold was not traced.
Until network protocol 50 the port judged every region by the owner's race
(`PastRules::owners_judge_sites`).
Set against the original's saves with the same dice, the areas queued in a turn
went where the next save has them in 80% of cases by the owner's race and 86% by who
lives there (the install's saves), 83% and 89% (turns 196 to 198), 80% and 97% (long run);
every one of 910 mines went right, 755 of 856 before.

**Whose farms reach the climate** (2026-12-30). Region slot `0xd4` (`0x6c04e0`)
sums `BioHRing` over the empire that holds the region, adds 4, and at 7 or more says yes.
Below that it asks slot `0xd8` (`0x6c05c0`): the planet's climate class for the
region's own people (slot `0x5c`, `0x6bf9f0`: slot `0x60`'s species, so in an
empty region the planet's most numerous) may be no more than that. So a
region of natives whom the climate suits can have farms on a planet too harsh for its
owner. Placing an area (`0x651800`), the check of a queued one (`0x651e70`)
and the planet screen's ADD TO REGION all ask it. Until network protocol 119 the
port asked it once for the planet, by its owner's race: it queued no farm there, and
dropped one that a loaded save had queued, paid for or not
(`PastRules::owners_farm`, `improvements::RegionFacts::farms`). Over every sixth turn from 30 on of
13 games of the original, its next save had a farm the port did not build in 33.5
cases before and 3.5 after; the other way round it was 7 both times.

**Ported** in `crates/moo3-sim/src/improvements.rs`: the order (new
`BuildArea`, wire tag 32: star, orbit, kind and the queue place, which
the governor uses; past the end means last), the cost, the queue paid by category 1, the
score and the region choice. A region's modifiers are the owner's with
its unrest state's effects, as the port's region output reads them. The
region is chosen when the area is queued, and a place zoned for it
(5.10, 2026-12-18; `ships-and-task-forces.md`, "Order 62"); an area no
region takes is lost. Buildings are ported too, in
`crates/moo3-sim/src/planet_buildings.rs` (passes 91 to 93, "Buildings
(pass 91)" below).

## Sharing food and minerals (pass 63)

Each empire's slot 77 (`0x673a20`, in the galaxy's ageing, after every
planet's turn) calls its `tAIEmpire` slot 18 (`0x6202f0`) twice, first with
1 and then with 0. This runs for people's empires too. Slot 18 hands the
call to the territory ministry's slot 19 (`0x65dcd0`).

**In each system** (`tAISystem` slot 19, `0x65cb60`, over the empire's
planets there):

1. In the second pass, each planet first runs slot `0x5c8` (`0x69fda0`):
   its stock (ledger `+0xb0`/`+0xb8`) loses the people's needs (`+0x0`,
   `+0x8`), and its balance becomes the stock less industry's wants
   (`+0x10`, `+0x18`).
2. The system adds up its planets' balances.
3. Food: each planet whose balance is below 0 needs minus that balance.
   It takes from the other planets in order, from each with a balance
   above 0, the smaller of that balance and what it still needs. This
   continues until it needs nothing.
4. Each amount goes through the system's slot `0x214` (`0x6daec0`): it is
   divided by 10, passed to the empire's slot `0x350`, then multiplied by
   10. The empire's slot only subtracts the amount from empire `+0x578`.
5. The giver's slot `0x3b0` (`0x69fac0`) gives the amount if its balance
   covers it. Otherwise it gives the whole part of a positive balance and
   the balance becomes 0. Either way, balance and stock both drop. What it
   gives is added to its food eaten (`+0x70`) in the first pass, or to
   used (`+0x78`) in the second.
6. The taker's slot `0x3ac` (`0x69fa40`) adds the amount to its stock and
   balance. In the first pass it also adds it to its shortage (`+0x90`),
   and a shortage above 0 is set to 0.
7. Minerals work the same way (slots `0x3b8`, `0x3b4`; eaten `+0x80`,
   used `+0x88`, shortage `+0x98`). The one difference: a planet counts as
   short only when the whole part of its balance is below 0.
8. If the system's food or mineral total was not 0 and the system is not
   blockaded (system `+0x8c`), each of its planets with a balance not 0
   joins an empire-wide list.

**Across the empire** (the rest of `0x65dcd0`): the planets on the list
share food, then minerals, the same way. The amount is not divided and
multiplied by 10 here, and a short mineral balance is any balance below 0.

Growth (planet slot 44) reads the met share as `(needed + shortage) /
needed`, so food that arrives in the first pass feeds people.

**What it does to industry.** The sharing comes before industry in the
empire's slot 77 (`tAIEmpire` slot 18 twice, then slots 42, 22, 23, 25
and 41: industry, gross product, the planets' `+0x38`, and taxes), so
factories run on minerals mined elsewhere in the empire the same turn.
Until pass 167 the port ran industry and gross product first, so shared
minerals lay unused. Against five autosaves in a row (52 planet turns) the
change brought the average gap from 6.3% to 3.0% for industry and from
6.5% to 2.8% for gross product. The rest is already there in farm, mine
and research output, before the sharing: the port's infrastructure is
1 to 3% above the saves' on most planets, and its unrest is lower.

**The order (7.4, 2026-12-17).** "In order" is the order the empire
gained them: the territory walks its systems as the sector keeps them
(the sector's systems list, saved as `(index, star, system)`) and
each system walks its planets as the system keeps them (`tSystemImp`,
saved as `(orbit, political unit)`), the homeworld first and each later
planet appended. In the long game 6 of 35 systems at turn 31 are not in
orbit order, and there the port, walking the map, fed a colony's
factories before the capital's: Zpalapaakt's capital made 10.8 industry
against the original's 14.6. The port keeps the order in
`Empire::holdings` (loaded from the saves, then brought up to date before
each economy step by `sharing::hold`: planets lost leave, planets gained
join at the end, those gained in one turn in map order). Long game: gross
70 -> 92 of 654, taxes in 97 -> 107, treasury 37 -> 42.

**Ported** in `crates/moo3-sim/src/sharing.rs`, between
`economy::planet_ledger` and `economy::planet_industry`, for every empire. Blockades keep a system out of the second step ("Blockades" above)
(the territory's second list, `+0x58`, holds other administrators to share after the
systems, but only its constructor `0x65d360` and destructor touch it: it is always
empty, plan 9.7). Growth's food share now reads
the shortage.

## Buildings (pass 91)

A building is a technology placed on a planet, in a region or in one
economy area. `tBuildingBase` (constructor `0x6641d0`, vtable `0x92504c`,
0x28 bytes) keeps the technology's id at `+0x08`/`+0x0c`, a copy of the
technology's `Tag_Values` at `+0x14`/`+0x18`, flags at `+0x1c` (destroyed;
a save still holds what the last turn destroyed, and areas with their flag
at `+0xc`, until the planet's next turn clears them, so since protocol 107
the port leaves them out as it loads one, and since protocol 117 keeps them
in `Planet::ruins` for the governor, which still counts them:
[`planet-governor.md`](planet-governor.md), "What was destroyed the turn before"),
`+0x1d` (working, 1 when made; only slot 6, `0x6645d0`, which destroys the
building, ever clears it, and slot 8 sets it: every byte write in the program
was checked, plan 9.45) and `+0x1e`, and a value at `+0x20` (2 when
made; slot 12 sets it, slot 13 reads it). Slot 1 adds the values of one
tag to a list, slot 2 adds all of them, slot 3 returns the id, slot 4 the
seat kind (`SystSeat` 1, `ImpeSeat` 2).

**Where they live.**

| Kind | List | Added by |
|---|---|---|
| Planet | colony `+0xb8`/`+0xbc` | planet slot `0x394` (`0x40a740`) |
| Region | region `+0x5c`/`+0x60` | region slot `0x94` (slot `0xd0` checks for one already there) |
| Area | area `+0x14`/`+0x18` | area slot 2 (`0x4067e0`; the government area's `0x66b6d0` also tells the empire) |

Which list a new building goes to comes from the technology's sort tags
(`0x6515f0`): a `DEA…` tag names an area kind (`0x667940`: `DEABioHa` 1,
` DEAMine` 2, `DEAManuf` 3, `DEAResea` 4, `DEAGover` 5, `DEAMilit` 6,
`DEARecre` 7, `DEASpace` 8; `0x64f7d0` picks the area), `Region` a region
(`0x64f6c0`, which also checks `MinRgPop`), `Planet` the planet. Region
slot 65 (`0x6c12c0`) removes destroyed region buildings and areas.

**What they do.**

- Planet slot 49 (`0x699c70`) clears the planet's own modifier list
  (`+0x50`) each turn; slot 48 (`0x699bb0`) adds the tax unrest, then
  every planet building that is not destroyed (all of its values), then
  runs each region's slot `0x158` (`0x6c0000`, the area hooks: the
  government area's infrastructure). Every planet and region lookup reads
  this list (planet slot 46, `0x6a1f20`), so a planet building's values
  reach the whole planet.
- An area lookup (`0x667cb0`) asks the area's own buildings for the tag
  first (only working ones unless told otherwise), then the region's
  list. So an area building changes only its own area.
- **Jobs.** Planet jobs (`0x698770`) are the `Employee` values on the
  planet's own list plus each region's (`0x6bf8a0`: its own list, then
  its areas). An area's jobs (`0x669880`) are `PopulationReq` for its type
  plus its buildings' `Employee` values. `0x4181f0` adds the `=` (and
  `?`) entries of a tag, so `Employee=0.125` is 0.125 jobs.
- The region's worth to an empire (region slot 88, `0x6bd690`) adds up its
  buildings' `Cost` and then does not use it (pass 183, `diplomacy.md`).
- **The region's list** (pass 97). Region slot 87 (`0x6bff60`) rebuilds
  the region's own modifier list at `+0x70` each turn: the two objects at
  `+0x50`/`+0x54` (slot 8 each), each area's slot 3 (the government
  area's infrastructure), every value of the region's buildings
  (building slot 2, whether working or not), then the unrest state's
  modifiers (`0x686580`), then `0x6bd590`. Every region lookup (slot
  `0xa4`, `0x6c0160`) reads that list before the planet's, and an area
  lookup falls back to it, so a region building changes its whole
  region. Region jobs (`0x6bf8a0`) count its `Employee` values too.
  Ported as `planet_buildings::region_modifiers` (used for the region's
  output, its area sites and its unrest) and in
  `economy::planet_staffing`.

**Homeworlds.** `0x4062d0` puts each region's starting areas in place; a
government area (code 5) also gets an `ImpeSeat` (on a capital) and a
`SystSeat`, when the last area the region has is that government area.
Then `0x40a540` builds the `…HomeWorldBuildings` table of the species'
kind (Standard, Geodic, Cybernetik, Elder): the `Planetary Buildings`
column on the planet (a map, so in map order and each once), the `Region`
column in every region, and each area column in every area of that kind.
Each is checked with `0x6645e0`, which looks up the technology and needs
every field it names at its level; it reads research record 0, the New
Orions', for every homeworld (for their own, before `0x40a780` gives them their
technologies: `new-orions.md`). Standard homeworlds get `BscSysMd` and
`SWLEMMod` (`Employee=0.125` each).

**Ported** in `crates/moo3-sim/src/planet_buildings.rs`: the building
lists on planets, regions and areas, homeworld buildings with the seats,
planet buildings' values on the planet's modifier list, area buildings'
values in their area's output, and building jobs.

### Ordering a building (pass 92)

A building is an improvement queue item keyed by its technology, with a
placement code worked out when it is ordered (`0x6515f0`):

- **Kind.** The technology's first sort tag in the `DEA…` list decides
  an area kind (`0x667940`). Without one, the first of `Region`,
  `Planet`, `FLUBot` and `GCResrv` decides; anything else is no
  building (code 0).
- **Area** (`0x64f7d0`, code `0x01KKSSRR`: kind, area slot, region). A
  `SystSeat` is only placed where planet slot `0x44c` (`0x6a34d0`)
  allows. For each region the owner holds, region slot `0xc8`
  (`0x6c0290`) lists its areas that can take it: the region's people at
  least the building's `MinRgPop`, the area of the kind, not destroyed
  and without one already (area slot 25); a building with the `System`
  tag also needs a `SystSeat` in that area, one with `Imperial` an
  `ImpeSeat`. The best region by the area placement score (`0x64fa40`,
  the same as for a new area) above -10000 wins, the first on a tie.
- **Region** (`0x64f6c0`, code `0x020000RR`): it walks the regions from
  the first; a region that has one already is skipped; the first region
  without one whose people are below `MinRgPop` ends the walk; the code
  is the last region the walk passed. So it is the last free region.
- **Planet**: `0x03000000`. **`FLUBot`, `GCResrv`**: `0x04000000`.

**Cost** (`0x664a70`, any other item type): the technology's `Cost`;
with the `Planet` sort tag, times the square root of the planet's
region count (planet `+0x1c` sub-object `+0x60`, slot 1); plus the
`mBuildAU` additions, times the multipliers, times the third factor
(`0x45df00`: planet `+0x28`, the Heavy Foot below), each step at least 0; then
truncated, or the `Cost` rounded when nothing is left. It takes
`MinTurn` turns, 1 when there is none.

**Finished** (AI planet slot 3, `0x651f90`, by byte 3): 1, area slot
`0x4c` puts it in the coded area, and when that fails asks `0x64f7d0`
again and tries once more; 2, unless the region has one already
(`0x6c0490`), a new building goes in through region slot `0x94`; 3, on
the planet through planet slot `0x394`; 4, AI planet slot `0x54`; 5 is a
ground unit (`GrndInfo` count).

**Checked in the queue** (`0x64ba60`, plan 9.7). Before the planet spends, its AI
looks over the improvement queue, and with the viceroy on over the planetary one,
and takes out what has no place any more. An area building whose area is gone or has
one already, or a region building in the same case, asks `0x6515f0` for another place;
an area building with none stays while an area of its kind is queued before it, though
the item at the head of the queue is never looked at (`docs/original-bugs.md`, row
112). A planet's building goes when its allowance is used up.

**`FLUBot` and `GCResrv`** (plan 9.7). `GCResrv` is on the ground units, which are
queued as units, not as buildings. The one `FLUBot` item is ComBots, a `PlanSecu`
one, so it belongs in the military queue; but what a queue is offered (`0x666020`)
asks the empire which bots it may build (slot `0x430`) only for the planetary queue
and drops the rest. So ComBots are never offered, and the unit `0x651c10` would make of
them (type 4 of species 20) never exists. The port offers none either.

**Ported** (`planet_buildings::BuildingRule`, `place_code`, `cost`,
`finish`; new order `BuildBuilding`, wire tag 45: star, orbit, the
technology's id and the queue place). The empire must know the
technology. A building item is a `BuildItem` with `building` set; it
shares the queue with economy areas. The `SystSeat` check (planet slot
`0x44c`: in the capital's system only the capital takes one) and the look over the
queue are in since plan 9.7. Not ported: the working flag, the AI's building choices (region
buildings' effects since pass 97; destroying buildings since pass 95; the
AI's choices since pass 93).

## Still open

- **Moons** (pass 125). After the regions' slot 85, planet slot 47
  (`0x699cf0`) works out the planet's mine and farm figures and hands them
  to each moon's slot 33 (`0x6b1a20`). The planet's figure is the average
  over its regions of `(MineEfficiency[level] + MineEff add) × MineEff mul
  × gravity` (`0x66df10`; farms `0x66af20`, from the fertility efficiency
  with the terrain bonus and `BioHaEff`), read from the region's own list
  and not the owner's (`0x6b4230` gets no empire for 255). The farm figure
  also adds the row of the planet's people (`0x6cab60`), with their
  empire's picks in it; the mine figure does not (pass 176: a race with a
  poor farming pick gets more from its moon's farms, exact on three of its
  four turns in the autosaves; new labourers came on the fourth). The gravity
  factor is `0x6692e0`, without `GravPen`. A moon's figure is the average
  of its regions' bare `MineEfficiency` (from the moon's minerals and the
  region's terrain; farms: `FertilityLevel[density][class]` with the
  terrain bonus, the class less the owner's `TFormRin` and at least 1),
  times the moon's gravity factor. When the moon's is higher, it pushes
  `MineEff` (or `BioHaEff`) `+= (moon - planet) × moon regions / planet
  regions / 2` onto the planet. Every homeworld template has a three-region
  moon richer in minerals than the planet, so capitals get about `+0.5`.
  Ported as `economy::moon_bonus` and `homeworld::moon_effects`. One
  computer capital in the saves fits `MineEff` add `-1 + 1/6` exactly: its
  race's poor-mining pick and a moon whose gravity costs it a quarter.
  The race that judges the moons (gravity, climate, minerals, farming picks)
  is that of the planet's main people (planet slot 170), not its owner's; the
  terraforming level stays the owner's (2026-12-26, the long game's saves).
- **Maintenance** (pass 126): the treasuries' other gap. The port had
  no military maintenance (budget item 9), which costs the New Orions
  1,040 AU a turn. Ported from empire slots 334 and 335; see
  [`ai.md`](ai.md), the finance adviser.
- How the rest of the treasury is spent. Slot 25 brings in the empire's grants
  ([`ui-layouts.md`](ui-layouts.md), "Grants to planets"). Tax rates are
  answered in
  [`government-unrest-research.md`](government-unrest-research.md).
- Planet spending is ported: the three build queues are paid (military, planetary, improvements), and category 4 pays for terraforming ([`terraforming.md`](terraforming.md), pass 100).
- The tag scopes passed to the modifier lookup (`0x667cb0`) are settled (plan 9.7):
  the area's own buildings, then the region's list, then on to the planet's. "Include
  inactive" (its last argument) takes buildings that are not working, and since no
  building ever stops working unless it is destroyed, it changes nothing.

## Debt interest (pass 103)

**The rates.** Each turn (empire slot 78, `0x6777c0`, which calls slot
291, `0x67b340`) an empire's surplus rate (`+0x308`) is set to `"0.06"`
and its debt rate (`+0x310`) to `"0.08"`, both read as fixed point
(`0x6f3f70`; 0.08 is 5242/65536). For the players the per-empire table at
`0x9d8d94 +4` marks with 2, the timed-game adjustments (`+0x318`,
`+0x320`) are added. Those come from order 94, which `0x6b4260` issues
with the `InterestRateAdjust` row for the player's segment of the turn
time (10 segments; the debt row runs -3 to +3, divided by 100); without
a turn limit (`0x9c7128` set) the order carries zeros. Slot 293
(`0x67ddb0`) reads the debt rate; slot 292 (`0x67dd90`) the surplus rate.

**The time value of money** (6.8 part 15). The end of a person's turn
(`0x44f920`, the TURN button or the timer running out) passes the game
clock's seconds, rounded, to `0x6b4260`, which keeps them at `+0x14`;
the turn's opening (`0x4d0140`) kept its own at `+0x10`. The segment is
`(+0x14 - +0x10) / (minutes x 60 / 10)` (the tenth in whole seconds),
rounded up by `0x6f3bb0` and held to 1..10. The table's two rows
(`0x9d8f00` surplus, `0x9d93b0` debt, by `0x6b3c80`) give that
segment's percentages, each divided by 100 (`fx_div_int`, truncating);
the order (a `tAICommandTwoArg` for the local player's empire) sets
`+0x318` and `+0x320` (handler at `0x6754f7`), which stay until the next
order 94. With the shipped table a turn ended in its first two tenths
pays 5% on debt instead of 8%, one ended in its last tenth 11%. The
surplus move changes nothing, as savings earn nothing. The port:
`moo3_data::rules::interest`, `Command::TurnTimeUsed { segment }` (the
order carries the segment, so a network peer cannot send any rate),
`Empire.rate_adjust`, `spending::{time_segment, rate_adjustments,
empire_debt_rate}` and the client's `queue_turn_time` (segment 0 puts a
moved rate back once a game has no timer). It uses real seconds where
the original counts its frame clock, which advances at most 0.1 s a
frame.

**A planet's debt** (`0x6ad060`, the last step of the planet turn). With
the colony's balance (`+0x88`) below 0: interest = `0x6f3b50(balance x
debt rate)` (the product by `0x6f47f0`, an integer times a fixed-point
value), stored at colony `+0x8c` and added to the balance through slot
288 (`0x69c870`). Otherwise `+0x8c` is 0. Nothing reads the surplus rate
for a planet: savings earn nothing, as the Readme says.

**The empire's figure** (slot 302, `0x67b290`, first thing in empire
slot 77, `0x673a20`): with the treasury at the start of the turn
(`+0x148`, copied from `+0x9c` by slot 44) below 0, `+0x328 =
0x6f3b50(treasury x debt rate)`, else 0. Slot 301 (`0x678010`) returns it.
It is read by the reports (the expense totals, slots 281, 347,
`0x678120`, `0x678050`, and the expense category 8, `0x420c40`) and by the
finance adviser, which makes it budget item 4. The next update after the
orders (slot 78) pays that item. (Until pass 169 these notes said it was
never paid. In autosaves 6 to 10 the next treasury comes out to the AU
only with it taken off, in all 8 cases with no unrest item to blur the
sum.) The treasury is the one left after the turn's items are paid and
before its taxes come in, so an empire that ends every turn in credit can
still owe interest.

**Rounding** (`0x6f3b50`). The value is divided by 65536 toward zero, then
one is added for a positive value whose raw bit `0x8000` is set, or taken
away for a negative value whose bit `0x8000` is clear. As the bit is read
from the two's-complement value, `-2.5` rounds to `-2` and a whole
negative number such as `-3` to `-4`. `Fixed::round` now does exactly
this.

**In the port**: `spending::pay_interest` after every planet's turn
(`homeworld::grow`), and `spending::debt_rate`. The empire's figure is
`Empire.ledger.debt_interest`, which `GameState::pay_budget_items` pays
the turn after. Not
ported: the timed adjustments (the port plays untimed games).
