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
   (`[0x9d8d94] + 0x68`: the `Modifier Scale` table of `Modifiers.txt`,
   rows whose `UpOrDown` is not `!`). `0x643af0` sets each entry's value
   from that table's column for the empire's war footing (empire slot
   `0x298`, `+0x14c`): `Peace and Prosperity` to `Holy War`. In the
   shipped table all five columns are the same, 1 or 0. `0x643c80` adds three more lists: the one under
   key `0x922e7c`, and the two from planet slots `0x4a0` and `0x4a4`.
2. **Scoring**, `0x644c70` (below).
3. The three remembered priorities of each of the planet's three queues
   (`tAIPlanet +0x30`, 3 × 3 integers) are cleared.
4. When planet slot `0x3c4` is set (planet `+0x178`), `0x643e30` scraps
   farms and mines the planet no longer needs (`ScrpFPct`, `ScrpFAmt`,
   `KeepFPct` and the mineral rows; see "Scrapping farms and mines").
   Then, whatever that slot says, planet slot `0x390` (`0x6aea70`) empties
   every zoning place marked as queued whose area is not among the first
   four items of the improvement queue, and takes that area out of the
   queue. Not ported, as it never finds one: no queue reaches a fifth item,
   and a planet that leaves its owner has its queued places opened as its
   queues are emptied (row 9.96, [`breakaway.md`](breakaway.md)).
5. The improvement queue (planet slot `0x470`, colony `+0x50`) is
   checked: `0x64ba60` drops items whose place is gone (an area whose
   region has no room asks `0x6517e0` for another; see
   [`economy-turn.md`](economy-turn.md), "Building economy areas") and
   then `0x643280` may add one item to it.
6. With slot `0x3c4` set, the same is done for the queue of planet slot
   `0x474`, then `0x64c910` (terraforming, keyed `TFormValtAIEmpire`).
7. `0x643190` asks research for the goals nothing serves ("Asking for
   research" below) and `0x64f240` keeps the empire's planet-defence
   value.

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
  area kind the tag is set to 0 (so what the table and the development
  plans gave it is lost, original-bugs row 110), gains `PlayDEAI` when the player asked
  for that kind, or loses `PlayDEAD` when the player asked for another.
  A request counts while its place is open (state 0) and has a kind. In
  the port (2026-12-24): `zoning::asked`, `PlanetFacts::asked`.
  It loses `DEARedNB` per area of that kind in the queue
  (`0x6676a0(kind, 2)`), and every kind loses `DEARedAB` when any area is
  queued.
* **Food.** Queued farms add their region's food potential (`0x66b0c0`),
  queued mines their mineral potential, queued factories their
  `0x648a90` value. When no region with room for an area has any food
  potential, ` DEAFarm` loses `PlayDEAD`; the same for mines. The food
  ratio is `r = max(slot 0x3fc(queued food), k)`, where slot `0x3fc`
  (`0x6a21c0`) is `(extra + balance + D) / D` with `D = max(1, needed)`.
  The target is `t = 1 + 3k`. When the planet needs food (ledger `+0x0`
  or `+0x10` above 0), the value is:
  - when slot `0x404` (`0x6a23e0`: balance plus needs above the food
    produced) holds, or the needs are exactly 0:
    `max((t − r) × 100, k) × NeedFood`;
  - else, with a balance below `XtraFood` or `r ≤ t`: `10 × XtraFood × NeedFood`;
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
  `ManufEff` gains `(the mineral value + |d|) × FactEff`. ` DEAManu` gains `d × ManDEA`. When
  the planet's usual build yield (`0x643050`: the list of slot
  `0x484` less its largest and smallest, over 3) is under 1, `ManufEff`
  and `OverProd` gain `(1 − it) × FactEff`, rounded. The list (planet
  `+0x180`, newest first in the save) holds what an AU of building money
  bought in each of the last five turns, 1 when none was spent
  (`0x69b440`, from slot 45). The smallest starts at 100, so a planet
  with no list yet counts as -33. In the port `Budget::yields`: one turn
  on from four of the long game's saves, 236 of 421 planets' newest entry
  is the same as the original's and another 150 are within 0.05. `ManuConv` gains `FactCons`,
  `ManuConB` `BioCons`; with factories, `ManuCapB` gains
  `(food ratio − (1 − k)) × FactCap` and `CraftsMa` the food and mineral
  values.
* **Pollution.** `max(slot 0x1f0 × PolClean, 70)` to `PolluAbs`,
  `PolluCln` and `Pollutio` (slot `0x1f0` is colony `+0xc4`). So even a
  clean planet wants buildings that cut pollution; the saves show the New
  Orions' capital queueing two.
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
* **Research.** When the planet has no more regions than general areas
  (any kind but spaceports) queued and built (slot `0x48c`; doubled at
  level 0): `x` = the empire's research points (slot `0x33c`, `+0x110`)
  over its research capacity (slot `0x344`, `+0x118`; 0 when that is 0),
  over its `OverRsch` adds plus 1 (1 when that is 0). The research areas
  below are the built ones (slot `0x490`), without the queue's.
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
* **Zones** (`0x648354` to `0x64867e`, level 0 or 2). Over farms, mines,
  factories and research (codes 1 to 4), the most and fewest built or
  queued. At level 0, with fewest < most and most > 1, one of the kinds
  with the most gains `SpecZone` (50). At level 2, with fewest < most, one
  with the fewest gains `(most − fewest) × BalZone` (50). Either draws the
  kind on the game stream (`rng(1, n + 1)`, upper end left out), also from
  a list of one.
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
  the greatest of 1, `RecCap`, `RecEff`, `  DEARec` for class 7, then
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
(only the first three places count). The improvement queue (2) has one
more rule: when two or more of its items were ordered by this governor
(entry `+0x20`, the orderer), the new item takes the place of the last of
the first three it beats, which goes, and is dropped when it beats none.
(An earlier version of this page took `+0x20` for the item's kind.) The
item is queued at once, so the split below sees it. An area takes a
region at once (`0x6517e0` for a spaceport, `0x64b5e0` otherwise), and
no region means no item. The new item's priority, as a whole number and
at least 1, is kept in `tAIPlanet +0x30`; the later places are moved back
from the front, so both end up with the weight the new item's place had
(original-bugs row 48).

## In the port (pass 62)

`crates/moo3-sim/src/governor.rs` scores the goals the eight areas
serve, prices each area the planet has room for (an area whose kind no
region would take, by [`economy-turn.md`](economy-turn.md)'s region
score, or that `zoning::offered` turns down, is left out), draws a goal
and an area, and places it among the improvement queue's first three
standings. `crate::ai` orders it with `BuildArea`, which now names the
queue place (`at`). One area at most per planet and turn, as in the
original; a full queue of three gets a new item only when it outranks
one of them, which a fresh area rarely does (each queued item gets at
least 300 for its place).

Since plan 9.3 (2026-12-23) the goal map holds every tag, starts at the
table's column (`Goals::start`) and is scored in full, but for the
differences below. A tag whose priority is under 1 is not in the draw of
goals at all (it used to count toward the average there).

Differences:

* Not scored: a person's requests.
* The level is the empire's regional zoning (`Empire::zoning`,
  `governor::zone`, `PlanetFacts::specialized`); see
  [`ui-layouts.md`](ui-layouts.md), "Empire policies".
* The draw uses the empire's AI stream, not the game stream.
* A queued farm or mine counts the best region's yield; the original's
  queued area already has a region, and the port places areas when they
  finish.
* The `+500` for an item of the military queue that the empire asked for
  is left out; the governor does not fill that queue. The `+500` for
  another's order and the two-item rule are in since pass 170
  (`BuildItem::governor`, `governor::replace`, `Command::RemoveBuild`,
  tag 71).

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
greatest of 1, `RecCap`, `RecEff` and `  DEARec` (an earlier version of
this page said the least). Then `p -=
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
it and the scrapping step, is the viceroy switch (5.10): set to 1 when a
planet is made (`0x692cd1`, `0x692fa3`, `0x6935a2`), it comes back from a
save as saved and is changed only by order 72 (see "The viceroy switch"
below). Every planet in the saves in hand has it set. Since pass 102
the seats are drawn too (below).

## What was destroyed the turn before

A building or area destroyed in a turn (by a revolt, a bombardment, an
event) is marked and goes only as the planet's next turn starts
(`0x6a5760`), after the governor has run. For the governor:

* the planet still has the building (slot `0x448`, `0x6a33a0`) and the
  region too (slot `0xd0`, `0x6c0490`): neither is offered again yet. The
  bases are counted without the destroyed (`0x6a3790`);
* an area still takes its general slot (region slot `0x7c`, `0x6bc6e0`),
  is one of its kind in the scoring (slot `0x80`, `0x6bc950`; planet slot
  `0x490`) and has its jobs (`0x6bf8a0`), but is not among those built
  (slot `0xc4`, `0x6c0210`) and takes no building (slot `0xc8`,
  `0x6c0290`);
* a seat in it is not there (region slot `0xcc`; area slot 25,
  `0x669940`, passes over what is marked), nor is any other area building
  lost from an area that stands.

In the port: `planet_buildings::Ruin` and `with_ruins` (protocol 117,
[plan](../plans/ching-even-battle.md)).

## The spending split (`0x64c910`, pass 101)

The governor's last step sets the planet's spending shares (colony
`+0x90`, seven 16-bit thousandths; see
[`economy-turn.md`](economy-turn.md), "Planet spending"). `B` is the
budget to split (planet slot 245), and every category is measured in
money. The amounts `a[k]` start at 0.

**Giving up.** When the balance is negative and its size is more than
twice the gross product, the planet asks its empire for `-balance + 1000`
and every share becomes 0. So does a budget under 1 (or under 1 after
pollution clean-up, slot 244, `0x69f350`: `Pollution::spendable`). An income under 1000 also asks the empire
for `1000 - income` (`0x64c780`, an AI command of type 20).

**Requests.** `0x61b720(owner, 6, planet)` gathers the orders a person
gave for this planet's shares (order 6) that the empire's AI still keeps:
12 turns each, one per category
([`orders-espionage-aging.md`](orders-espionage-aging.md), "Kept orders").
Each has a category, a share (capped at 1000)
and a weight `p`, rounded up; it sets that category's band to `share x B /
1000` (at most `B`), widened by `10(10 - p)` thousandths either way. With a
weight of 10 or more, so for about the first ten turns with a good ruler,
the share does not move at all. A band
holds its amount (`0x61bb00`, unsigned). The amounts of categories 1 to 6
start at their bands' middles, 0 without one. When categories 1 to 5 all have
bands of no width, the amounts are those and the split is done (cut, if
they pass `B`, by `0x64f140`: in the order 4, 5, 2, 1, 3, down to each
band's floor, then to nothing).

**The target.** With income `I` (planet slot 34: `+0x30` plus `+0x3c`)
and balance `M`, by the empire's spending setting (`+0x150`, setting
order 1; every empire starts at 1, `0x671c10`):

* 0: `I x min(B x 1000 / I, 1200) / 1000`;
* 2: the same with 880;
* 1: when `M > I` (unsigned), `I + (M - I) x 25%`; when lower,
  `max(I + (M - I) x 20%, I / 2)`; equal, `I`.

The port follows all three (`spending_ai::target`); the player sets it
on the finance screen (order 22 with setting 1, `SetSpendingPolicy`).
For 0 and 2 the original returns `I x min(...) / 1000` straight away,
without the ratio step.

The result goes through a ratio in thousandths (`r = aim x 1000 / I`,
then `I x r / 1000`), truncated both times; with no income it is 100. A
negative balance compares as a huge unsigned number, and the quarter step
then wraps to a huge target. Less fixed amounts and pollution clean-up
(slots 187 and 128), at least 0, at most `B`: that is `S`.

The clean-up of slot 128 (`0x6a0780`) is that of what a person's requests build:
it hands the amounts of categories 1 to 3 to slot 190 (`0x69a2b0`), which has
slot 363 say what they buy, with their own clean-up paid out of them, and prices
the pollution of that alone. With no requests it is `cost(0)`. Until protocol 106 the
port priced all of the money ([plan](../plans/kept-share-clean-up.md)).

**The military's band.** `0x6865f0` reads the war footing's
`MilSpendingCap` (`hi`) and `MilSpendingFloor` (`lo`) from `unrest.txt`
`EconUnrest` (`0x95d240` and `0x95d290`, fixed values in rows of five
footings). Both become 0 when `hi < lo`; `lo` is at least 0 and `hi` at
most 100. As shares, `lo' = lo + (hi - lo) / 4` (at least 0.05) and
`hi' = lo + 3(hi - lo) / 4`; `S x lo'` and `S x hi'`, truncated, less
category 1's fixed amount (slot 251 with category 1, `0x64d870`: the
planet's military upkeep, colony `+0xa0`), at least 0, make the band
(created; or, if a person's order set one, that one narrowed to
where they overlap, or to its nearest end where they do not). The port left the upkeep
out until pass 212; with it, the New Orions' capital splits its money as
in autosaves 8 to 10 to within a thousandth. `a[1]` starts at the band's
floor. If the amounts now equal `B` the split is done; above `B` they
are cut as above.

**A first factory.** When industry capacity is under 15 and the
improvement queue starts with an industry area (item kind 2, code 3),
category 3 takes everything up to `B`.

**Wants** (`0x64c140`). Each queue's first three items are priced in
rounds: round `i` prices item `i` of each queue at the build points it
still needs (`+0x10 - +0x1c`) on top of all points of earlier rounds,
through slot 364 (`0x6a0fe0`: `OverDriveProd` tiers at the planet's
industry capacity, the level from `OverProd`, truncated), less what the
earlier rounds cost. When the round's points together cost more than its
items one by one, the difference is shared by `max(items in the queue
(at most 3), the queue's remembered priority for round i)`. The queue
wants are the sums (the military's held in its band). Research wants
slot 366 of its capacity (`0x6a1140`: what buying the whole capacity
costs at `OverDriveRsch` prices), terraforming `min(to finish, cost of
one step)` when possible (slots `0x1ec`, `0x1e8`, `0x1dc`), and slot 131
adds the pollution clean-up the queues' spending would bring.

**Short of money** (`S` below the wants). Three rounds, each with these
wants: the queues' round-`i` costs, terraforming's whole want, and
research's half, quarter and quarter; each at most its band's top. The
money left is `S` less the amounts. If it covers the round, every
category takes its want. Otherwise it is shared by weight among the
categories that want something: categories 1 to 3 weigh their queue's
remembered priorities for the round (`tAIPlanet +0x30`, 3 x 3, set by
`0x643280` from the first three items' priorities, rounded and at least
0, for the queues the governor fills; cleared each turn), terraforming
`w`, `w/2`, `w/2` with `w = max(50, TFormVal's goal)`, research 75, 75,
50. A category takes `a + money / total weight x weight` (truncated), at
most `a +` its want, held in its band; what is left over goes, in the
order 3, 2, 1, 4, 5, to those still short (research always counts as
short by half its want): all of it when under 4, else half each time.

**Enough money.** Every category takes its want (the queues a third of
the pollution extra each); the planet asks its empire for `2 x wants -
balance` when positive. What is left of `S` goes to terraforming when its
want is above 0 and the planet's class is not 0, else to research.

**Military against research.** When the military gets less than its
queues want and less than research, and research more than three times
its capacity, research gives up `min(research - 2 x capacity,
research / 2, (research - military) / 2, military want - military)`
(held in its band). The military takes it: its band, if the split made
it, is dropped; a requested band is widened.

**Shares.** Each of categories 0 to 5 gets the least share in
thousandths that pays its amount (slot 252, `0x69b2c0`: `a x 1000 / B`,
truncated, then up by one at a time, at most ten times). Over 1000 in
all, the excess is cut evenly (rounded up, so a little more can go) from
what each has above its band's floor, then, in a second pass, from the
floors too. Every share that differs from the colony's is ordered (slot
332, `0x692370`: order 6). When research money is more than its capacity
the planet asks the empire for research buildings (`ReseaCap`,
`ReseaEff`, through `0x61b680`).

**In the port** (`crate::spending_ai`, `Command::SetSpendingShare`, tag
46, `EconUnrest`'s two rows in `MilitaryBuild`). `ai::planets` remembers
the priorities of the first three items of the queues it fills and runs
the split after them, ordering the shares that change. Since pass 170 it
works on the queues with this turn's new items in them, counts last
turn's grants (planet `+0x3c`) in the target's income, and sends the
money asked of the empire (`Command::AskMoney`, tag 72; see "Asking for
money"). A person's kept shares are
`spending_ai::Request`s from `government::kept_shares` (`KeptOrder`, tests
`a_persons_shares_hold_the_split`, `real_kept_shares_hold_the_viceroy`);
a computer empire's planets have none. Until 2026-12-24 the viceroy moved
a person's shares the next turn. The race for
terraforming's class test is that of the most numerous people on the planet
(slot `0x2a8`), and what the next step costs is rounded up (`0x6f3bb0`). Until
network protocol 137 the port took the owner's race: on planets where another
people is the larger part the viceroy put an eighth to a fifth of its money
into a climate the original leaves alone, and that came out of research.

### Asking for research (`0x643190`)

Both steps file requests with the empire's research ministry (`0x61b680`),
which draws its goal from them the same turn, after every ministry's slot
9 ([`ai.md`](ai.md), "The research goal").

* **Research money past the capacity** (end of `0x64c910`): with money `a`
  and capacity `c`, `ReseaCap` and `ReseaEff` are asked for at
  `min(1000, (a - c) x 10 / c)`, or 1000 when `c` is 0.
* **Goals hardly served** (`0x643190`): while the queues are filled, each
  candidate item counts once for every goal it serves. A goal with a count
  below 2 and a priority above 1 is asked for at `priority / (count + 1)`.
  The priority is read as unsigned, so a goal below 0 asks at about 4
  billion ([bug 162](../original-bugs.md)). `PlayDEAD` makes one of ` DEAFarm`
  and ` DEAMine` on every planet where no region with room for an area
  (slot `0x7c`) could grow food or mine; farms and mines already there make
  no difference (`0x645a6d`).

The jump lanes between the capital and the planet come off the weight. The
job has no leader, so no bonus.

**Against the saves** (one turn from each of 14 of the long game's, 132
empires' draws): the original has no goal but a weight in 85, the port in
82; `ManufEff` in 27 against 38; no other tag in more than 5. Before, the
port never had a goal. The New Orions' weight is the same number in 10 of
the 14 (58,040,080 and the like) and within 14 in two more.

### Short queues and empty governors (pass 217)

Logged from the running original (autosaves 6 and 7, a breakpoint on
`0x64c910`, `0x64c140`, slot 131 and slot 252), two things the port did
differently:

* **A short queue comes round again.** `0x64c140` steps each queue's
  ring list once a round whether or not it has an item there. A queue
  with fewer items than the rounds reaches its end marker (no item, so
  nothing that round) and then starts over at its first item. One
  improvement with 2 points left behind three ships is priced in rounds
  0 and 2: on one planet its want became 33 + 256 = 289 rather than 33,
  and that money went to improvements instead of research. Item `i` of
  a queue of `n` is its `i mod (n + 1)`th, none when that is `n`
  (original-bugs row 78).
* **No candidates, no weights.** `0x643280` returns before it sets the
  remembered priorities (`tAIPlanet +0x30`) when the governor's list of
  things to build (`0x666650`, then the requests of `0x652240`) is
  empty, so they stay as cleared that turn. The port had set them from
  the queue's items first.

Against autosaves 6 to 10, one turn each, the 36 computer empire turns:
grants and research items 21 to 22 of 36, gross product and taxes in 30
to 31, unrest 32 to 31, treasury 20 to 19. The planets whose split
changed match their saved shares exactly, or to a few thousandths, where
before some were off by a hundred or more; the treasury and unrest lost
one each where the new split's money moved the turn's other figures.

### A queued factory's supplies (pass 219)

In the scoring's loop over the improvement queue (`0x644c70`), a queued
factory (code 3) is priced by `0x648a90`. That gives three figures, from
industry's `BaseCapacity` efficiency `e` and capacity `c` (`0x669510(3)`,
`0x669530(3)`, the table's own numbers, no modifiers) and the
`FactoryConversionRate` rows at the planet's `ManuConv` and `ManuConB`
levels (`0x669550`):

* minerals it will use: `e x c x rate / 10`;
* bio goods it will use: `e x b x rate_b / 10`, where `b` is the
  `ManuCapB` capacity (`(0 + add) x mul`), only when `b` is above 0;
* what it will make: `e x c` when it uses minerals, plus `e x b` when it
  uses bio goods.

The minerals and bio goods are taken off the queued amounts that the
food and mineral ratios add (slots `0x3fc` and `0x3f8`). A queued mine
adds its region's minerals and a queued factory then takes its own use
away. The port had left the factory's use out. Maarag's capital
(autosave 6) has a mine and a factory queued. The original's mineral
ratio there is `(-3 + 7.56 + 16.2) / 16.2 = 1.28`, logged at the return
of `0x6a2060` (+5 for the mine, -8 for the factory). The port had
`(5 + ...)`, 1.78: it saw minerals to spare. So it rated the factory 84
and the mine 0, where the original rates them 25 and 45 (`0x649020`,
logged at its return). Now they come out 25 and 44, and the planet
splits its budget as the original's does (216 military, 181
improvements, 41 research). Its gross product and taxes in now match
the next save. Maarag's grants still differ on that turn: the port's
adviser drew the one-in-ten chance of extra spy money there, a draw of
its own stream. Autosave compare: gross and taxes in 31 to 32 of 36.

## Asking for money (pass 170)

At the end of the split the governor asks its empire for money, when the
amount is not 0 (`0x64c780(0, amount)`: order 20, empire slot 258
`0x675800`, which adds the governor and the amount to the list at empire
`+0x8c8`). The amount:

* starts at what the planet's own tax income (`+0x30`) lacks of 1000;
* with debt over twice the gross product (the split is given up), at
  least the debt plus 1000;
* with money for every want, is instead `max(2 x wants - balance, 0)`.

So a planet with a good balance asks for nothing, and the planets that
cannot pay for what they want get the grants. How they are shared out is
in [`ui-layouts.md`](ui-layouts.md), "Grants to planets".

**Against the autosaves** (47 planet turns): the average gap in a
planet's shares (the sum over the categories, in thousandths) went from
169 to 158, to 138 with planets' upkeep (pass 171), and to 65 with
pollution clean-up and the queues' real spending (pass 173,
[`economy-turn.md`](economy-turn.md), "Pollution"). The clean-up is added
to the wants (slots 131 and 130), and the saves show it as a small equal
share in empty queues.

## Seats and the queue's limits (pass 102)

**The seats' values.** `0x64a7a0` gives the imperial seat 1000 on the
empire's capital (empire slot 85) when it lacks one, else -1000.
`0x64a330` gives the system seat -100 unless (names below: the system's
main planet is the empire's system `+0x1c`; "has" is planet slot 274,
`0x6a33a0`, which finds a seat in a government area and says a planet has
`MoblCent` when it is the capital, and otherwise looks on the colony's
building list):

* the planet is not in the capital's system (slot 301, `0x6a62c0`: the
  system byte of `0x694000` against the capital's), or the main planet
  has no imperial seat, or the planet is the main planet; and
* the main planet has no system seat, or the planet is not the main one.

Then, with `P` the planet's people (slot 19) and `M` the main planet's:

* when the main planet has the seat (so this is another planet): if the
  main planet has neither the imperial seat nor `MoblCent`, `P > 5` and
  `P > 2M`, the value is `(P - 2M) x 300`;
* otherwise, when the main planet lacks `MoblCent` or this is the main
  planet: if `P > 5` and (this is the main planet or `P > 2M`), `50 P`,
  plus 50 when it has a kind-5 building (slot 226) or room for an area
  (slot 270 with `(0, 0, 1)`), plus 500 when the planet has the
  imperial seat.

In the scoring, an imperial value above 0 becomes the `ImpeSeat` goal,
adds to `  DEAGov` when the planet has no government area, and adds to
the system value when the planet lacks the system seat. A system value
above 0 becomes the `SystSeat` goal and, with no government area, adds to
`  DEAGov`. A seat's priority is `1 +` its goal (serving it), or -10 when
the goal is not above 0 (`0x649020`, `0x9232a8`, `0x9232c0`).

**The queue's limits** (`0x666020`). Besides those already queued, the
planetary queue (queue 1) drops what the planet has. A `System` building
(`0x666680`) needs the system's main planet, an `Imperial` one
(`0x6666d0`) the capital. Then by sort tag: one of the special tags (the
list at `0x9d8e9c`), or a `Planet` place, needs an allowance (slot 272,
`0x6a3170`) above the number queued. The allowance is 1 when the planet
lacks the building, else 0. The exceptions are the bases (`GFightBa`,
`GDirFBas`, `GMissBas`), which allow `1 -` the planet's `FightBas`,
`FireBase` or ` MisBase` values (slot 373, `0x6a3790`, over the planet's
buildings), and the ship yard, which needs no `ShipYard` value and a
region with a factory area (slot 292, `0x6a41d0`, with 3). With a
government area on the planet (slot 292 with 5): a system seat needs slot
275 (`0x6a34d0`: not in the capital's system unless it is the capital),
and the imperial seat needs the main planet with a system seat.

The main planet is set to the first of the system's planets when the old
one leaves (`tSystemImp` slot 15, `0x6d9d00`) and moved by slot 14
(`0x6d9d30`).

It is set to the first planet the empire gains there (slot 74, `0x6d9d60`).
Slot 14's caller is planet slot 262 (`0x6a26e0`, a building added): a
finished `SystSeat` makes the planet its system's main one (an `ImpeSeat`
its empire's capital, by the empire's slot 14). Slot 14 also has the old
main planet give up its `SystSeat` and `System` buildings for money
(planet slot 320, `0x6a53e0`): the first seat of each government area pays
its `Cost` times `ScrapVal` (0.5) and the region's `ScrapVal` multipliers, and
one building of the planet's own list for each technology with the `System`
tag its owner has finished pays its whole `Cost`; the sum is cut once and goes
to its balance. It is the same field that names whom the
system's tax goes to, so a save says it: on the turn-200 save it is the
planet with the seat in all 97 systems with one.

**Which areas** (`0x665b60`, case 2). Kinds 2 to 7, and farms when slot
`0x450` (`0x6a3530`) allows, while some region has a general slot free
(planet slot `0x438`, region slot `0x7c`: two, less those built in and
those planned for it and not yet built) and fewer areas are queued (slot
`0x428`) than twice the regions less those built (slot `0x48c`). Else only
the kinds with an open place the owner asked for (slot `0x380`). So a place
the governor planned and lost (`docs/original-bugs.md`) stops it offering
areas there, and it takes a building instead. Offering them all the same,
the port drew a Mine on Achird VI each turn and queued nothing.

**In the port** (`governor::system_seat`, `imperial_seat`, `SeatFacts`,
the `ImpeSeat` and `SystSeat` goals; `planet_buildings::has`,
`allowance`, `regions_with`, `BuildingRule::special`; the whole filter is
`planet_buildings::takes`, which the governor, the local defence and the
planet screen's build list share; `zoning::offered` for the areas). The main
planet is the one the system's tax goes to (`ai::main_planet`,
`system::collects`, `system::set_main`): the one the save names, else the first
in the empire's holdings. The old one gives up its seat as it moves
(`demolition::give_up_seat`). The
capital is the home system's planet with the imperial seat, else its first.
Kind-5 buildings (slot 226) are not counted; a seat's room for an area is
any region with a general slot free.

## Classifications and development plans (5.10)

**Classifications.** Every colony has two classes, colony `+0x10` and
`+0x14` (the `PLCLS` list of `wsEnumsPlanetary`: 0 No Class, 1 All
Planets, 2 Frontier, 3 Secondary, 4 Primary, 5 Core, 6 Red Ring, 7 Yellow
Ring, 8 Green Ring, 9 Paradise, 10 Sweet Spot, 11 Mineral Poor, 12 Mineral
Rich, 13 Low and 14 High Biodiversity, 15 Small, 16 Large, 17 to 22 and 30
by focus, 23 New, 24 Newly Conquered, 25 Newly Acquired, 26 Ravaged, 27
Unrest, 28 Besieged, 29 Starving, 31 to 35 Player Defined). The planet
turn (`0x699100`) sets them after the planet's value (`0x6a65b0`): it asks
planet slot `0x49c` (`0x6a6620`) for two and writes each unless the new
one or the one there is 31 or more, so a player's own class stays. Orders
23 and 24 (`tPlanet` slot 1) write the first and second class as sent
(24 then falls into order 99's code). The panels do not show the stored pair:
PLANET CLASSIFICATIONS (`0x5846d0`) and the other planet panels (`0x57f070`) ask
slot `0x49c` afresh, and show the stored one only where it is 31 or more. So a planet
conquered this turn reads Newly Conquered at once, though the save still holds the
loser's pair. Afresh is the choice only: the value it goes by is the one the last planet
turn left at `+0x168`, which neither a panel nor a load works out again
([`planet-classifications.md`](../plans/planet-classifications.md)). The turn it goes by is then the save's
own number, one below what the counter is while the next turn is played.

`0x6a6620`, the first class:

1. Starving (29) when the food ratio (slot `0x3fc` with 0, the
   governor's `Supply::ratio`) is below 0.5.
2. Unrest (27) when the worst region's state (slot `0x2c4`, `+0x14c`) is
   3 or 4.
3. New (23, slot `0x53c`): not the owner's capital, fewer than 15 turns
   since colony `+0x78`, and neither mark below. Newly Conquered (24, slot
   `0x540`): under 15 turns and `+0x7b`. Newly Acquired (25, `0x544`):
   under 15 turns and `+0x7a`.
4. Core (5) in the owner's capital system (slot `0x4b4`: the capital's
   system's place, `+0x60` slot `0x3c`, against the planet's slot `0x554`).
5. Otherwise the size class: Frontier (2, slot `0x4b0` = `0x6a6420`) when
   on a border (slot `0x538`), outside the capital's system and worth at
   most 250 (`+0x168`); else Secondary below 451, Primary below 667, then
   Primary on a border and Core off it. When this is below the size class
   the colony already has (the first of its two in 2 to 5), it is
   replaced as in 6.
6. With no class yet (or a lower size class) the resource classes:
   slot `0x548` (the planet's focus, 1 to 8 giving 18, 17, 19, 20, 21, 22
   and 30) comes first but `tPlanet`'s answers 0; then Mineral Rich when
   the minerals (body slot `0x6c`, `+0x30`) are 3 or more, High
   Biodiversity when the biodiversity (`0x64`, `+0x38`) is, Small under 4
   regions (`+0xfc`), Large from 10, Mineral Poor under 2, Low
   Biodiversity under 2; else unchanged.

The second class: after Starving, Unrest when in revolt, or Besieged
(28) when colony `+0x200` is set (nothing sets it); after Unrest, New,
Newly Conquered or Newly Acquired as above, else the size class (with no
Core test); after New, Newly Conquered or Newly Acquired, the size class;
after anything else the resource classes of 6, ending with the climate
class of the people with the most there (slot `0x2a8`, body slot `0x5c`
= `0x6b1430`): 0 Paradise, 1 Sweet Spot, 2 and 3 Green Ring, 4 and 5
Yellow Ring, 6 and 7 Red Ring. When the second is still 0, or equals a
first outside 2 to 5, it becomes the size class.

**Owners' turns.** The ownership check (`0x69c8b0`) notes the turn in
`+0x78` (the original's counter, already the next save's number) when a
planet is settled from nobody (`+0x7a` and `+0x7b` cleared) and when all
its regions are another empire's (`+0x7b` set: conquered); a lost planet
has both cleared. One in revolt notes the turn and has both cleared just before
it breaks away (`0x69d565`). Nothing in the turn sets `+0x7a`. A planet given to
another empire, or lost by a bankrupt one, keeps its turn and marks
([`given-planet-marks.md`](../plans/given-planet-marks.md)).

**On a border** (slot `0x538`, `0x6a6320`): the planet's star (system
`+0x60`, a `tStar`) keeps a list of the empires with a system there
(`+0x130`, one `tSystemImp` each, added by its constructor `0x6d9700`).
An empire gets one with its first planet there (`0x6761d0`) and with its
first *region*: its people settled on a planet nobody owns, or regions it
took on another's (`0x6bcc08`, `0x69cd84`).
More than one there, or at a star one link away (the star's `+0x48`:
lanes, off-road links and wormholes) more than one or one that is not the
planet's owner, is a border.

**Development plans.** Order 45 (`tEmpire` slot 1, `0x674c30` case
`0x2d`) puts a plan's `Type_ID` (or nothing) in one of three slots of a
class: `0x671130` and `0x671110` on the map at empire `+0x214` (saved as
the player's `field_1d8`, empty in every autosave seen, for computer and
person alike). `DevelopmentPlans.txt` (`0x6707d0`) gives each plan a
`Modifiers_Affected` list (`PlanMine`: `MineEff += 100, MineCap += 100,
DEAMine += 30`, ...) and `PlanGravities` the slots' weights 1, 0.7 and
0.3; its `EmphasisLevel` table is loaded and never read. When the
governor sets up its goals (`0x643c80`, after the focus column) it adds,
for class 1 (All Planets, `0x922e7c`) and for each of the planet's two
classes (slots `0x4a0`, `0x4a4`), every plan's values times the slot's
weight twice (`0x643d30` multiplies by it, then again), so a second plan
counts 0.49 and a third 0.09.

**In the port** (`crates/moo3-sim/src/classes.rs`): `Standing` on each
planet (classes, the turn, the two marks; imported from the save's colony
`field_10`, `field_78`, `field_7a`), set after the economy and before
ships land (`GameState::planet_classes`); owners' turns are noted where
the turn already finds new owners (`new_rates`). `Plans` on each empire
(imported from `field_1d8`), orders 23/24 as `SetPlanetClass` and 45 as
`SetDevelopmentPlan`, and `governor::score_from` starts from the plans'
goals. Against the long game's
autosaves 30 to 40 the classes match for 487 of 533 colonies, counting the
empires with planets at a star. Counting those with a region too (plan 9.4),
the saves of turns 30 to 100, ten turns apart, match for 758 of 828, with
Frontier differing for 28. Of 46 systems there without a planet of their
empire 38 have a region of it; 9 of those are planets just settled, with
nobody on them yet, which the import leaves out. The other 8 are not
explained.

## The viceroy switch (5.10)

Planet `+0x178` (read by planet slot 241, `0x6af2d0`) is the planet's
viceroy. The planet screen's economy panel shows it as the `PEconAIB`
button (`0x4cb270`); pressing it calls planet slot 243 (`0x6a1a40`), which
sends order 72 (`tPlanet` slot 1 case `0x48`), and the order stores its
byte there. Every planet starts with it set (`0x693500`).

With it clear:

* the viceroy (`0x6436d0`, see
  [`government-unrest-research.md`](government-unrest-research.md)) leaves
  the planet's tax rate alone, so a rate set with order 4 stays;
* the planet's governor (`0x64f4a0`) does not scrap farms and mines
  (`0x643e30`), does not fill the planetary queue and does not split the
  budget (`0x64c910`); it still adds to the improvement queue;
* for a person's planet (player type 2), the military's build step
  (`0x6297a0`) orders nothing for it and runs no local defence for it
  (it keeps its place in the order); a computer empire's planets are
  not checked.

Order 4 on a planet with no colony falls through to case `0x48` and sets
the switch from the rate's low byte
([`original-bugs.md`](../original-bugs.md), 84).

**In the port:** `Planet::viceroy_off`, `Command::SetViceroy` (tag 89,
order 72) and `Command::SetPlanetTax` (tag 90, order 4). The tax viceroy
(`homeworld`), the governor (`ai::planets`), the build step (`ai::ships`)
and local defence check it; the save import reads `+0x178`.

## Scrapping farms and mines

`0x643e30` runs with the viceroy on, unless the owner's side of the system
is blockaded (`tSystemImp` slot `0x1c4`). It looks at the farms, then the
mines, and marks one of each at most (order 2, "Pulling areas down" in
[`economy-turn.md`](economy-turn.md)).

It goes on only with plenty of the good: the ratio (planet slots `0x3fc`
and `0x3f8` with nothing extra, at least 0) above `ScrpFPct` or `ScrpMPct`
percent (200, 150), the balance above `ScrpFAmt` or `ScrpMAmt` (75 both),
and slot `0x404` or `0x410` (balance plus needs above what is made) false.

* **Farms** may go from regions whose fertility gives an efficiency of 5 or
  less (`0x6695e0`), when they made less last turn (area slot 26, `+0x40`)
  than `KeepFPct` (30) percent of the food balance.
* **Mines** may go from regions with a mineral level below 3, when they made
  less than `KeepMPct` (50) percent of the *food* balance (`+0x170`; the
  mineral one is `+0x178`): [`original-bugs.md`](../original-bugs.md), 154.

Each starts at minus its output, rounded; double that when the region is good
for the other thing (minerals above 3 for a farm, fertility above 7 for a
mine). With `low` the lowest of them, at most 0, each then weighs
`its own - low + 1` and keeping them all weighs `2 x (1 - low)`. One is drawn
with squared weights and a floor of a fifth of the average, so the least
productive is the likeliest and most turns nothing goes.

**In the port:** `governor::scrap`, `homeworld::food_and_mineral_areas` and
`ai::scrap_areas`. It is rare. In turns 30 to 99 of the long game no planet
of the original's shows such a mark on plenty of food and minerals, and the
port gives none. The turn 200 save has 327 farms and 1,777 mines, none
marked; the port marks two mines in the six turns after it.
