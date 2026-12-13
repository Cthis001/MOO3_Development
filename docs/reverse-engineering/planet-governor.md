# The planet governor (pass 61)

Every planet has an AI planet object (`tAIPlanet`, vtable `0x923720`).
Its slot 18 (`0x64f4a0`), reached from the territorial administration's
slot 18 through the system's, decides what the planet builds next. It
scores goals, draws one, draws an item that serves it, and puts that item
in the right place in a build queue. It runs for computer empires (and
for a person's planets left to the viceroy). Numbers named in `Code`
style below are rows of `AIPlanet.txt`'s `PlanetAIValues` table, read by
`0x642760`; a row the table does not have counts 1.

## The run (`0x64f4a0`)

1. **Goals.** A map from an 8-character key to a fixed-point priority.
   The keys are modifier tags (`BioHaCap`, `ManufEff`, ...) and area
   tags (` DEAFarm`, ` DEAMine`, ` DEAManu`, `DEAResea`, `  DEAGov`,
   `  DEAMil`, `  DEARec`, `DEASPort`; `0x667a20` gives an area code's
   tag). `0x6427e0` seeds it, with 0, from a global list
   (`[0x9d8d94] + 0x68`, entries whose type is not `!`). `0x643af0` sets
   each entry's value from that list's column for the empire's focus
   (empire slot `0x298`). `0x643c80` adds three more lists: the one under
   key `0x922e7c`, and the two from planet slots `0x4a0` and `0x4a4`.
2. **Scoring**, `0x644c70` (below).
3. The three remembered priorities of each of the planet's three queues
   (`tAIPlanet +0x30`, 3 × 3 integers) are cleared.
4. When planet slot `0x3c4` is set (planet `+0x178`), `0x643e30` scraps
   farms and mines the planet no longer needs (`ScrpFPct`, `ScrpFAmt`,
   `KeepFPct` and the mineral rows).
5. The improvement queue (planet slot `0x470`, colony `+0x50`) is
   checked: `0x64ba60` drops items whose place is gone (an area whose
   region has no room asks `0x6517e0` for another; see
   [`economy-turn.md`](economy-turn.md), "Building economy areas") and
   then `0x643280` may add one item to it.
6. With slot `0x3c4` set, the same is done for the queue of planet slot
   `0x474`, then `0x64c910` (terraforming, keyed `TFormValtAIEmpire`).
7. `0x643190` and `0x64f240` finish (request bookkeeping and the
   empire's planet-defence value).

## Scoring (`0x644c70`)

Names: `pop` is the planet's population (planet slot 19, `0x698d70`),
`jobs` the sum of the planet's `Employee` modifiers over its regions
(slot `0x21c`, `0x698770`), `max` its population limit (slot `0x2ac`),
`level` the empire's slot `0x290(4)` (1 when outside 0 to 2), and
`k = 0.1`. The colony's ledger is at colony `+0xd0` (see
[`economy-turn.md`](economy-turn.md)), so food needed is ledger `+0x0`
plus `+0x10` (people and industry) and the food balance is `+0xa0`;
minerals are `+0x8`, `+0x18` and `+0xa8`. An empty planet (`pop ≤ 0`)
scores nothing.

* **Area counts.** Each region's two general areas (region slot `0x80`)
  and each type-2 item queued on the planet count toward their kind.
* **Unemployment.** `u = (pop − jobs) / pop`, doubled when below 0;
  `Employee += u × UnemPri`.
* **A person's requests** (colony `+0x74`, 16-byte entries): for each
  area kind the tag starts at 0, gains `PlayDEAI` when the player asked
  for that kind, or loses `PlayDEAD` when the player asked for another.
  It loses `DEARedNB` per area of that kind in the queue
  (`0x6676a0(kind, 2)`), and every kind loses `DEARedAB` when any area is
  queued.
* **Food.** Queued farms add their region's food potential (`0x66b0c0`),
  queued mines their mineral potential, queued factories their
  `0x648a90` value. When no farm exists and no region has any food
  potential, ` DEAFarm` loses `PlayDEAD`; the same for mines. The food
  ratio is `r = max(slot 0x3fc(queued food), k)`, where slot `0x3fc`
  (`0x6a21c0`) is `(extra + balance + D) / D` with `D = max(1, needed)`.
  The target is `t = 1 + 3k`. When the planet needs food (ledger `+0x0`
  or `+0x10` above 0), the value is:
  - when slot `0x404` (`0x6a23e0`: balance plus needs above the food
    produced) holds, or the needs are exactly 0:
    `max((t − r) × 100, k) × NeedFood`;
  - else, with a balance below `XtraFood` or `r ≤ t` (the left operand
    of `0x6f4170` was lost; read as `r`): `10 × XtraFood × NeedFood`;
  - else `max(1, ScrpFPct − 100r)`.

  With no needs it is 5.

  ` DEAFarm` gains it over (farms + 1); with a farm, `BioHaCap`,
  `BioHaEff` and `BioOutPt` gain it whole.
* **Lush and rich regions.** A region with fertility above 7 (region slot
  `0x1c`) adds `LushReg` (halved, or ×¾, or ×n/2 by the planet's slot
  `0x64` value) to ` DEAFarm`, squared at level 0. A region with minerals
  above 3 (slot `0x18`) adds `RichReg` to ` DEAMine`, squared at level 0.
* **Minerals.** The same shape with slot `0x3f8`, slot `0x410`,
  `NeedMin`, `XtraMin` and `ScrpMPct`; the target gains `k` once more
  when the planet's people eat minerals and again when they eat no food.
  `MineCap` and `MineEff` gain it whole with a mine; ` DEAMine` over
  (mines + 1).
* **Industry.** `d = (mineral ratio − 1) × 100`. With `d > 0`, or minerals
  short and the ratio above `1 − k`: when the factory potential plus the
  planet's industry (slot `0x2d4`) is under 20, ` DEAManu` gains
  `(20 − that) × 10`; then ` DEAManu` gains `FrstFact` with no factory,
  else `ManufCap` gains `d × FactCap`. Otherwise, with factories,
  `ManufEff` gains `|d| × FactEff`. ` DEAManu` gains `d × ManDEA`. When
  the planet's average factory efficiency (`0x643050`: the list of slot
  `0x484` less its largest and smallest, over 3) is under 1, `ManufEff`
  and `OverProd` gain `(1 − it) × FactEff`. `ManuConv` gains `FactCons`,
  `ManuConB` `BioCons`; with factories, `ManuCapB` gains
  `(food ratio − (1 − k)) × FactCap` and `CraftsMa` the food and mineral
  values.
* **Pollution.** `max(slot 0x1f0 × PolClean, 70)` to `PolluAbs`,
  `PolluCln` and `Pollutio` (slot `0x1f0` is colony `+0xc4`).
* **Farm reach.** With the planet `c` climate classes from ideal: above 4
  and the food ratio under `1 − k`, `BioHRing` gains `FarmRing × c`; at 4 or
  less it loses `FarmRing`. `EcoSystm` gains `(2 − the regions' lowest
  slot 0x24) × BioHaCap`.
* **Gravity.** `GravPen` gains `|planet gravity − the race's| × GravPen`.
* **Room.** With `pop / max` above 0.7, `MaxPop` gains
  `int(ratio × PopCap)`; below 0.7, when food and minerals are not short,
  `mPopGrow` gains `(0.75 − ratio) × PopGrow`.
* **Terraforming.** With planet slot `0x1ec` and slot `0x1e8` or `0x1e4`
  above 0: `TFormCst` gains `5 − slot 0x1e4`.
* `mMaintAU`, `mBuildAU` and `mTaxColl` each gain 5.
* **Research.** When the planet has no more regions than research areas
  queued and built (doubled at level 0): `x` = empire slot `0x33c` /
  slot `0x344` (0 when that is 0), over its `OverRsch` (at least 1).
  With a research area, `ReseaCap`, `ReseaEff` and `OverRsch` gain
  `ImpRes × x`; `DEAResea` gains `ResDEA × x` over (research areas + 1).
  `TTperPop` gains `TTPPop`.
* **Infrastructure.** `Infrastr` gains `(ReseaEff + ManufEff + BioHaEff
  + MineEff) / 3`; `CorrCap` gains that sum over 12.
* **Unrest.** `w` is the planet's worst region unrest (slot `0x2cc`).
  `  DEAGov` gains `GovDEA` with exactly one government area. With any,
  `GovCap` and `GovEff` gain `w × UnrGov`; `  DEAGov` gains `w × UnrGov`
  over (government areas + 1), then is multiplied by the planet's
  `GovEff` and `GovCap` products. Recreation the same with `UnrRec`,
  `RecCap`, `RecEff`, `  DEARec`; military with `UnrMil`, `MilCap`,
  `MilEff`, `  DEAMil`.
* **Spaceports.** `DEASPort` gains `SPort × (recreation areas + 1)`,
  `SPortCap` and `SPortEff` gain `SPort`.
* **Military.** The system's military areas (system slot `0x17c`) plus
  the planet's: none, `  DEAMil` gains `SysMlDEA`; one, `SysMilD2`.
  Planet slot `0x460` above 124: `MilUni`.
* **Zones** (level 0 or 2). Over farms, mines, factories and research
  (codes 1 to 4), the most and fewest built. At level 0, with fewest <
  most and most > 1, one of the kinds with the most (a draw on the game
  stream, `rng(1, n)`) gains `SpecZone`. At level 2, with fewest < most,
  one with the fewest gains `(most − fewest) × BalZone`.
* **Seats.** The system and imperial seat values (`0x64a330`,
  `0x64a7a0`) above 0 add candidate items `SystSeat`/`ImpeSeat` and, with
  no government area, add to `  DEAGov`.

## Items and the draw (`0x643280`)

The planet's buildable items (`0x666650`) each get a priority from
`0x649020(code, type)`, which also records which goals the item serves
(`0x648ed0`). The item's cost `c` is its build cost (`0x664a70`). Its
priority `p`:

* **An area** (type 2, codes 1 to 8): `2 + Employee × jobs(kind)` (the
  area's `PopulationReq`, `0x6696e0`; it serves `Employee` when both are
  above 0), plus twice the goals it serves:

  | Code | Serves |
  |---|---|
  | 1 farm | `BioHaCap`, ` DEAFarm` |
  | 2 mine | `MineCap`, ` DEAMine` |
  | 3 factory | `ManufCap`, ` DEAManu` |
  | 4 research | `ReseaCap`, `DEAResea` |
  | 5 government | `GovCap`, `mTaxColl`, `  DEAGov`, `CorrCap` |
  | 6 military | `MilCap`, `PlanDef`, `  DEAMil` |
  | 7 recreation | `RecCap`, `RecEff`, `  DEARec` |
  | 8 spaceport | `mAddGold`, `SPortCap`, `DEASPort` |

  A goal not in the map adds nothing.
* **A ship** (type 1): `1.25 + PlanDef × 1.25`.
* **Anything else** (buildings): the seats' values, `SPort` for class 5,
  the least of `RecCap`, `RecEff`, `  DEARec` for class 7, then
  `−5 × (turns − 1)` and each of its technology's tags (not `Cost` or
  `MinTurn`) times the goal's priority. A seat worth nothing is −10.

The result is `10p / c` (`c` of 0 counts 1). For areas and ships a result
between 0 and 1 becomes 5; for others one above 3 is divided by 3.

Each item already queued gets a priority too (`0x64a910`): its own, plus
500 when it has no `+0x20`, plus, when it is under way, `max(500 ×
share, 1) + max(√turns / 3, 1) × 100`, plus `max(3 − place, 1) × 300`,
and 500 for queue 0's item the empire asked for (empire slot `0x2c0`); at
least 1.

**The draw** (`0x64ab80`). A weighted list with squared weights and a
floor of 0.2 × the average (`"0.2"` at `0x9235d8`; the share of the
largest is `"0"`) gets every goal that is served by some item, with its
priority as a whole number as weight (goals at 0 or below are left
out). A goal is drawn from the game stream; a drawn goal with no item
is removed and the draw repeats. The list is then emptied and gets the
goal's items, weighted by their priorities, and one is drawn. The item
goes into the queue before the first queued item whose priority is lower
(only the first three places count): in the improvement queue an item
of the same kind already queued is moved up instead when the new one
beats it; in queue 2 the same when two are queued. An area takes a
region at once (`0x6517e0` for a spaceport, `0x64b5e0` otherwise), and
no region means no item. The new item's priority is kept in
`tAIPlanet +0x30`.

## In the port (pass 62)

`crates/moo3-sim/src/governor.rs` scores the goals the eight areas
serve, prices each area the planet has room for (an area whose kind no
region would take, by [`economy-turn.md`](economy-turn.md)'s region
score, or that the queued areas already fill, is left out), draws a goal
and an area, and places it among the improvement queue's first three
standings. `crate::ai` orders it with `BuildArea`, which now names the
queue place (`at`). One area at most per planet and turn, as in the
original; a full queue of three gets a new item only when it outranks
one of them, which a fresh area rarely does (each queued item gets at
least 300 for its place).

Differences:

* The goal map starts empty (the original seeds it from a list by the
  empire's focus, not mapped).
* Not scored: lush and rich regions, research (`ImpRes`, `ResDEA`: the
  empire fields they read are not mapped), zones (the empire's level is
  taken as 1), seats, `MilUni`, the factory efficiency terms, a person's
  requests, and every goal no area serves.
* The draw uses the empire's AI stream, not the game stream.
* A queued farm or mine counts the best region's yield; the original's
  queued area already has a region, and the port places areas when they
  finish.
* The improvement queue's special case (an item of the same kind already
  queued) and the queued items' `+500` terms are left out.

## Buildings (pass 93)

**Which items** (`0x666650`). The list starts with the technologies the
empire knows whose research type is a building (`0x55be80(empire, 0,
3)`), in map order; `0x666020` keeps those for this queue and drops the
rest; `0x665b60` then adds the areas (case 2) and `0x6653d0` does
nothing. A technology's queue comes from its `ApplicationsClasses` type
(`0x666720`): `PlanEcon`, `SystEcon` and `SystSoci` are queue 2 (the
improvement queue, with the areas), `PlanPlan` queue 1 (filled only when
planet slot `0x3c4` is set), `PlanSecu` and `SystSecu` queue 0. Dropped
from queue 2: one already queued (`0x6676a0`); a `System` building when
the planet is not its system's first (system `+0x1c`), an `Imperial` one
when it is not the empire's capital; then by place:

* a `DEA…` sort tag (list `0x9e3630`, kind by `0x667940`): no region with
  an area that takes it (planet slot `0x43c`, `0x6a3100`, each region's
  slot `0xc8`); `SystSeat` and `ImpeSeat` also need a government area and
  the seat rules (`0x490`, `0x44c`, `0x448`);
* `Region`: every region has it already (`0x444`, `0x6a3650`, region slot
  `0xd0`);
* `Planet`: the planet's allowance (`0x440`, `0x6a3170`: 1 less what it
  has, with `GFightBa`, `GDirFBas`, `GMissBas`, `ShipYard` special) is
  used up by those built and queued;
* `FLUBot`: by its bots class.

**Its priority** (`0x649020`, any item but an area or a ship). `p` starts
at 1. A seat adds its own goal (`0x9232a8`, `0x9232c0`) and is -10 when
that is 0 or less. Class 5 bots (`0x682a30`: `MineBots` 0, `BioBots` 1,
`ComBots` 2, `ManuBots` 3, `MickBots` 4, `EconBots` 5, `GovBots` 6,
`HapyBots` 7, `SciBots` 8) add the `SPort` planet value; class 7 the
least of 1, `RecCap`, `RecEff` and `  DEARec` when above 0. Then `p -=
5 x (turns - 1)`, and each of the technology's values (not `Cost` or
`MinTurn`) whose tag is in the goal map adds the goal's priority times
the value's worth `w` (`0x418ab0`, on the `Modifiers.txt` table
`Modifier Scale` at `[0x9d8d94] + 0x68`):

| Op | `w` |
|---|---|
| `+`, `=` | `Scale Factor x v` |
| `-` | `-(Scale Factor x v)` |
| `*` | 0: -10000; 1: 0; above 1 or at most -1: `10v`; between -1 and 0: `100 / v`; between 0 and 1: `-10 / v` |
| `/` | `*` of `1 / v`; 0 stays 0 |

A tag whose `UpOrDown` is `-` turns `w` around; a tag the table lacks is
worth 1. The item serves the goal when `w > 0`. An `mTaxColl` value then
multiplies `p` by `cost / 5`. The result is `10p / cost` (`cost` 0 counts
1): for bots one above 3 is divided by 3, for anything else one between 0
and 1 becomes 5.

**In the port.** `governor::building_priority` and `value_worth`; the
`Scale Factor` column is now loaded (`ModifierScale::scales`, carried as
`ResearchRules::scales`). `crate::ai` puts the known `PlanEcon`,
`SystEcon` and `SystSoci` buildings with a place
(`planet_buildings::place_code`) and not yet queued before the areas,
draws as before, and orders a drawn building with `BuildBuilding`. The
planet's own buildings' values now count in the governor's modifiers, as
in the order. Since pass 99 the governor also fills the planetary queue
(queue 1, colony `+0x34`) the same way from the `PlanPlan` buildings the
empire knows, with no areas. Planet `+0x178` (slot `0x3c4`), which gates
it and the scrapping step, is set to 1 when a planet is made (`0x692cd1`,
`0x692fa3`, `0x6935a2`), comes back from a save as saved, and is changed
by nothing else found, so the port treats it as always set. The seats are
left out of the draw (their goals are not scored, and the original prices
a seat whose goal is 0 at -10). Not ported: the seats'
goals, the special planet allowances, and goals the port does not score
(a building serving only those is never drawn, as in the original when
their priority is 0).
