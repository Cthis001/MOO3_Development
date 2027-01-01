# Government, taxes, unrest, research spending and order names (Ghidra pass 7)

Notes from the seventh pass over `moo3.exe` (GOG v1.25, Ghidra 12.2,
2026-12-10). Written in our own words from the decompiler output; no
decompiled code is kept in the repo. Addresses are virtual addresses. All
arithmetic is the game's 48.16 fixed point (see
[`combat-and-columns.md`](combat-and-columns.md)); "modifier" means an entry
in the modifier stack described in [`economy-formulas.md`](economy-formulas.md).

How sure each part is: the order of operations and which table feeds which
step are clear. Where the meaning of an object field is inferred, the text
says "probably".

## TL;DR

* **Unrest is a modifier sum.** Every cause of unrest adds an `MdUnrest`
  modifier (with a tag naming the cause) to the planet. Taxes, oppression,
  starvation, war spending, government change and government buildings all
  feed the same list.
* **Tax unrest uses a marginal schedule.** Unrest from taxes depends on how
  far the planet's tax rate is above or below the government's normal rate
  (`GovtTaxPercents`), priced band by band like income tax brackets with
  `UnrestTaxMod`.
* **The unrest check is a 2d15 roll.** Each turn the unrest score picks a
  row of `UnrestCheck` and the sum of two rolls of 1-15 picks a column. The
  cell is the change in unrest state (-2 to +4).
* **Government buildings cut unrest and raise tax collection.** Level 1-5
  buildings use `GovUnrestReduce`, `GovTaxMoney` and `GovInfrastructure`,
  with System and Imperial seats adding their columns, scaled by diminishing
  returns (`GovDimRet`).
* **Research projects accumulate points against a cost and can overrun.**
  Each turn a project gets cost x per-turn percentage x funding level
  (0/25/50/75/100/125 %). Passing a randomised progress point triggers an
  overrun that adds 1-45 % to the cost; finishing early spills bonus points
  into the next project.
* **Order types now have names for 83 of 104 types**, read from the
  dispatch switches of the objects that execute them (empire, planet,
  sector, system, fleet group, diplomacy, intelligence).

## Unrest

### Tables (`unrest.txt`, loader `0x687550`)

| Table | Kept at | Used for |
|---|---|---|
| `UnrestCheck` | `0x95c3b8`, 30 columns x 31 rows of ints, column-major | Per-turn unrest roll |
| `EconUnrest` | values `0x95d240` (11 rows x 5 war stances), tags `0x95d3f8` | Military spending unrest |
| `UnrestTaxAdjustment` | two vectors at `0x95d61c` | AI tax adjustment (see below) |
| `UnrestTaxMod` | keys `0x95d638`, values `0x95d644` | Tax unrest schedule |
| `UnrestBad` | values `0x95d450`, tags `0x95d4c0` (14 rows) | Causes of unrest |
| `UnrestMisc` | values `0x95d530` (5 rows x 3), tags `0x95d5a8` | Oppression, social state, unemployment |
| `UnrestEffects` | modifier lists `0x95d5d4` (6 states) | What each unrest state does |

`UnrestEffects` rows are the unrest states: Content, Unrest1, Unrest2,
Unrest3, Revolt, Subjugated. `0x686580` adds the list for a *region's*
current state (region slot 2, `+0x1c`) to the region's own modifiers
(`+0x70`); it is called from the region's modifier rebuild (`0x6bff60`)
after the areas' and buildings' modifiers. So an unrested region makes
less food, minerals and research, and its unrest is multiplied.

### The unrest check (`0x6864d0`)

1. Roll twice with the game RNG, each roll 1 to 15 (the RNG call at
   `0x6f67b0` returns a value in `[lo, hi)`; it is called with 1 and 16).
2. Find the first row whose threshold (column 0: 0, 5, 10 ... 145, then
   32767) is at least the unrest score.
3. The column is `roll1 + roll2 - 1`, so sums 2 to 30 map to the sheet's
   columns headed 2 to 30.
4. The cell is the result. In the shipped table it ranges from -2 (calm
   down) to +4. Low scores mostly give 0 or a step down; high scores step up
   unless the roll lands in the middle of the bell curve.

If no row's threshold is reached it returns 4. The result is a change of
unrest state (see below).

So two regions, or two planets, with the same score can be in different states. In the
original's save after QA's tax rise (2026-12-28) all six regions of a homeworld hold 25.18
and two of them are at Unrest1; with other dice none was, nine times of nine
([plan](../plans/unrest-levels.md)).

### A region's unrest each turn (region slot 3, `0x6be820`)

Each region keeps an unrest score (`+0x20`, region slot 4) and a state
(`+0x1c`): 0 Content, 1 to 3 Unrest1 to Unrest3, 4 Revolt, 5 Subjugated.

1. A subjugated region (state 5 or more) is left alone.
2. A region with no people (`+0x10 <= 0`) becomes content with score 0.
3. Otherwise, over the region's `MdUnrest` entries (region slot 41 with
   flags 7: the region, its planet and its parents):
   `score = raising x product(*, /) + lowering`, where *raising* is every
   `+` entry above 0 and every `-` entry below 0 (`0x4182e0`), and
   *lowering* every `+` entry below 0 and every `-` entry above 0
   (`0x418390`). Multipliers (`UnrestEffects`' `MdUnrest*=1.2` and so on)
   only scale what raises unrest.
4. If the score is at least 0, or the region is not content, the unrest
   check runs on `trunc(score)`, and a non-zero result moves the state,
   clamped to 0 (Content) and 4 (Revolt).
5. `0x6be950`: a peopled region in revolt rolls two `[1, 51)` dice and
   calls region slot 64 with the total: the revolt itself (below, row 9.8).

The planet's unrest (planet slot 179, `0x699a20`) is the highest of its
regions' scores, and at least 0; the viceroy reads it.

Ported in `crates/moo3-sim/src/government.rs`: the score, the check and
state, tax and oppression unrest, and the states' effects on each
region's output. Each turn the viceroy runs first, then every planet works
with the states its regions had, and pays; only then, as the last step of its
star's turn, comes each region's unrest update (`homeworld::unrest_turn`;
until network protocol 63 the port did that before the work). Starvation unrest is ported too (see Starvation below), and so are the
two Harvester causes (11 and 12; see
[`economy-turn.md`](economy-turn.md), "Harvesters feeding").

The planet screen's UNREST tab (`0x57d4b0`) counts planet slot 178
(`0x699ae0`) instead: the scores of the regions with people added up, at
least 0, "across" the number of those regions. Its factors are the first four
causes of slot 176 whose tag is not an unrest state's (`0x90fca0`). In the
port: `government::unrest_count`.

Every modifier carries the name of its source (`+0x20`), and slot 176 adds up
what each name raises (region slot 5, `0x6be540`): an addition for its value,
a multiplier for what it adds to all that raises unrest there. So a leader
with `MdUnrest*=1.05` is a cause (`LEADER`), as are the events an empire or a
planet lives through (`EvEmpMod`, `EvPltMod`) and harvesters (`HarvEat` for
those they eat, `NoHarvFd` for their own hunger). The screen shows the text a
name has in `wStrings` ("Leader Effect", "Oppressometer High"), a race's own
name, or the bare tag (`HighTax` has no text). Just after a load there is no
`Piracy`: loading fills the lists (`0x4ac6c0`, `0x4ac140`) but does not weigh
piracy (`0x6da8d0`), which the next turn does. In the port:
`government::Causes`, `homeworld::find_unrest_causes`, and `cause_name` on the
planet screen.

### The revolt (`0x6be950`, row 9.8)

`0x6be950` is the tail of region slot 3 (`0x6be820`), which takes a
pointer to a count. After the score and the check, when the region's
population (`+0x10`, compared with `0x6f44d0`) is above 0 and its state
(`+0x1c`) is 4 (Revolt):

1. Two `rng_range(1, 0x33)` draws on the galaxy's stream (`+0xb0`), one
   after the other: the strength is their sum, 2 to 100.
2. Region vtable `+0x100`, slot 64, is `0x6c0620`: the same collateral
   damage a bombardment does (see
   [`ground-combat.md`](ground-combat.md), "Bombardment", a region's share), called
   with target class 2 (`CollatCl`), that strength, the same stream and
   empire -1, so no attack event (`0x5becb0`) is posted. It picks
   weighted targets among the region's buildings and areas
   (`CollatSz`/`CollatDs`, class 2 doubled), pulls a stripped area down
   one time in ten, then `strength / 5` times the population loses
   `0.02 x population / max` (max: the region's room for the race). It
   returns how many
   buildings and areas went, which slot 3 adds to the count.

The caller is planet slot 359 (`0x699630`, the star step): after the
forced labourers' cause (kind 9) it runs every region's slot 3 (the
regions at `+0xfc` to `+0x100`), summing the counts, and sets planet
`+0x14c` to the highest state. (The ownership check hands a conquered planet over
later in the turn and puts its regions at Unrest2, so for that one turn `+0x14c`
says 5, Subjugated, and so do the screens; seen in an original save,
2026-12-26.) If the planet's owner is the local player
and the count is above 0 it posts `RevoltDestroyBuildings` (string
`0x92a234`, referenced at `0x6997b3`) through `0x587170` with the planet
as `%Value1%` and the count (`0x6e9b40`) as `%Value2%`. The sitrep texts
`REVOL001` to `REVOL003` show it as "Buildings Destroyed". A computer
empire's revolts wreck the same, with no report. A planet that leaves in
revolt is `RevoltPlanetLeft` (`0x6aeca0`, see `breakaway.rs`).

**In the port**: `government::revolt` (two `range_i64(1, 51)` draws, then
`planet_buildings::collateral` with class 2 and
`ground::bombard_population`), run from `homeworld::unrest_turn` right after
each region's unrest update; the planet's total goes to the owner as
`reports::kind::REVOLT_DESTROY_BUILDINGS` (every owner gets the report,
since the port has no local player in the rules; the client shows only its
own). Tests: `planet_buildings::tests::a_revolt_wrecks_its_region`.

### When unrest is worked out (pass 168)

The autosaves settle what counts. In one turn:

1. **Orders** (turn step 12, `0x4ac530`): empire slot 47 fills the
   modifier lists a first time. Then empire slot 78 ends with the budget's
   unrest item (`0x679ae0`), which buys reductions from last turn's unrest.
2. **Aging** (`0x4ac190`): empire slot 49 clears the lists (planet slot
   49, `0x699c70`, clears planet `+0x50`), then slot 47 fills them again.
3. The spending and sharing steps run.
4. **The star step**: planet slot 358 (`0x699150`, growth), then slot 359
   (`0x699630`), which runs each region's slot 3, the unrest score. The
   planets have worked and paid by then (`0x673a20`), so a region's new state
   counts from the next turn
   ([plan](../plans/high-taxes.md)).

Two things follow:

- **Unrest from taxes counts twice.** It goes on a list of the colony's
  own (`+0x258`), which planet slot 49 does not clear, so both fills stay.
  Both use the viceroy's new rate, or a person's: orders are carried out
  first (`0x4a66e0`). It does not build up over the turns, as nothing
  empties the list but a turn's opening makes the colony's record afresh from
  the snapshot (`0x60a730` calls `0x6923c0`) and does not read the list back.
  The oppression entries go on the region's list and count once. A person's
  higher tax shows the same two entries in the original's own save (home tax
  21% raised to 25%, turn 5: 33.33 in every region, two of 30 over -26.67;
  [plan](../plans/early-unrest.md)).
- **The budget's unrest item works.** Its entries on planet `+0x50` are
  cleared, but it also keeps each on the empire (`+0x8d8`, `+0x8dc`,
  `+0x8e0`: records of 16 bytes, a planet and an amount), and slot 47 puts
  those back in aging. So a reduction counts once, in the turn it is paid
  for. An earlier pass missed the second list and called the item useless.

### Military and recreation areas (pass 168)

Both calm unrest in their slot 4, beside the government areas (planet slot
47). Their slot 3 counts them first: on the planet (slot 268, colony
`+0x20c` and `+0x204`) and on the owner's side of a system (`tSystemImp`
slot 92: `+0xdc`/`+0xe0` military, `+0xd4`/`+0xd8` recreation; the second
of each pair for the areas that reach one lane away, counted in the
neighbouring systems too). The counts pick the rows of `MilDimRet` and
`RecDimRet`. `lv` is the slot 18 capacity, truncated.

Military (`0x66d1f0`), `eff = (Extra + MilEff adds) x MilEff multipliers x
infrastructure x gravity`, all times `Governmod` row 2 for the owner's
government:

| From `lv` | Calms | By `MilDEA` `UnrestRed` |
|---|---|---|
| any | the area's region only | row 0 |
| 2 | the planet | row 1 x `MilDimRet` column 0 |
| 3 | the planet | row 2 x column 1 |
| 4 | the owner's side of the system | row 3 x column 2 |
| 5 | the same, and the owner's systems one lane or wormhole away | row 4 x column 3 |

Recreation (`0x66e3d0`), `eff = (Extra + RecEff adds) x RecEff multipliers
x infrastructure`, with neither the gravity nor the government:

| From `lv` | Calms | By `RecDEA` **`Tourism`** |
|---|---|---|
| any | the planet | row 0 x `RecDimRet` column 0 |
| 2 | the planet | row 1 x column 1 |
| 3 | the owner's side of the system | row 2 x column 2 |
| 4 | the same, and the owner's systems one lane or wormhole away | row 3 x column 3 |

`RecDEA` has an `UnrestRed` column, which no code reads (`0x95a2c8` and its
rows have no references); slot 4 reads `Tourism` beside it. The player's
capital in the autosaves fits that reading exactly.

**In the port**: `gov_areas::military_pushes` and `recreation_pushes`, with
`sharing` for the counts.

**Against the autosaves** (52 planet turns): the mean gap in unrest fell
from 3.77 to 0.52, with 28 exact (5 before). Most of what is left is the
computer empires' own choice of unrest budget: with the save's budgets put
in, 43 are exact. The other nine are not explained: two are 3 too low, one
new colony reads 0 in the save, and the rest are off by 0.3 to 1.3.

**Re-measured (row 9.8)** with `autosave_compare::planet_unrest` on the
same saves (`savegames_backup/AutoSaveHistory`, turns 6 to 10): 48 of 52
planet turns were exact on main (passes after 168 had fixed five of the
nine), now 50 of 52, and every tax rate matches. The four that were left:

- **Two capitals** (Baztutil turn 6, Elaraa turn 9) were one calming entry
  too calm. Each had just finished a second government area. Area slot 33
  stores the planet's staffing in the area (`+0x28`) when planet slot 31
  runs, before the build queue, so an area finished this turn has no
  staffing until next turn: its capacity is only what forced labourers
  give, under level 0, and its slot 4 pushes no calming (its tax entry is
  x1). It still counts in `GovDimRet`. Fixed: `homeworld::produce` notes
  the areas the build queue just finished and `gov_areas::Staffing` gives
  them 0 for the rest of the turn (test
  `real_new_government_areas_calm_from_the_next_turn`).
- **Two are the random events' dice**, not unrest: on turn 7 the port's
  event row 26 (`MdUnrest x1.05`) struck Vunuurlis and the original's did
  not; on turn 8 the port's row 40 (`+15 MdUnrest`) struck the new colony
  Ktekazeer where the original's row 26 did. They follow the RNG drift
  of the event step (row 7.4).

The trunc-equal raw differences on Maarag (turn 6) and Elaraa (turn 8)
come from the computer empires' unrest budget item (item 3 exact 34 of
36), the finance adviser's choice (row 7.4).

### Causes of unrest (`0x685c50`)

`0x685c50(cause, amount, list)` adds one `MdUnrest` `+` modifier, tagged
with the cause's 8-character tag, when the amount is positive. Index =
row of `UnrestBad`, then five war stances.

| # | Cause (tag) | Unrest added |
|---|---|---|
| 0 | Starvation (`Starve`) | amount x (value / 100), value 5; see Starvation below |
| 1 | Societal Corruption (`SocCorr`) | **Nothing.** The code zeroes the amount, so this row is switched off. |
| 2 | Piracy | amount x 3. Called from `tSystemImp` slot 17 with a value clamped to -99..99, from the game's second turn (the turn counter `[0x9d8d94] + 0xa` above 1); see Piracy below. |
| 3 | Pop can't move (`PopNoMv`) | amount x 1 |
| 4 | Protracted war (`LongWar`) | amount x 3 |
| 5 | Planet under siege | flat 15 |
| 6 | Other planet in revolt | (4 - amount) x 5 |
| 7 | Monetary policy switch (`MonPolSw`) | flat 10 |
| 8 | Military presence (`MilPres`) | amount x -3 |
| 9 | Social sect FLU (`SocFLU`) | amount x -5 |
| 10 | Tech advance (`TechAdvU`) | **No case in the switch.** The sheet says "formula in code", but this function never handles it. Not found elsewhere yet. |
| 11 | Eaten by harvesters | amount x 2 |
| 12 | No harvester food | flat 20, always (no amount check); added by the planet update to its harvester regions |
| 13-17 | War stance 0-4 | see below |

The rows are numbered in `UnrestBad`'s order, which the loader
(`0x687550`) reads row by row into the tags at `0x95d4c0` and the values
at `0x95d450`. Direct callers: region growth (`0x6bccc0`, kind 0, onto
the region's list), the system (`tSystemImp` slot 17, kind 2), a planet
function at `0x699660` (kind 9), planet slot 21 (kind 12) and region code
at `0x6bebe0` (kind 11). The other kinds may be reached through the
pointer at `0x8e36a8`.

**Starvation.** Region growth adds it whenever the share of the race's
food needs met is under 1, fed or starving: `(1 - food) x (5 / 100)`, so
at most 0.05 unrest per region. The amount is the share unfed, not pop
units. Ported in `starvation_unrest`, from the same food share growth
uses.

**Military spending (13-17).** The amount is the military spending gap for
the empire's war stance. Positive: `amount x UnrestPerExcess[stance]`,
tagged `MilSpCap`. Negative: the same `UnrestPerExcess` value is used again
(not `UnrestPerDeficit`), tagged `MilSpFlr`, so under-spending *lowers*
unrest. That looks like a bug in the original: the sheet clearly means
"points per percent under the floor". Errata decision needed (see
[`../rules/manual-vs-game.md`](../rules/manual-vs-game.md)). Pass 105:
nothing calls `0x685c50` with kinds 13 to 17. Its only callers pass kinds
0, 2, 9, 11 and 12 (the pointer at `0x8e36a8` is an entry in a table of
function ranges, not a call), so military spending never adds unrest and
there is nothing to port.

**Social sect FLU (9).** Planet function `0x699630` (planet vtable
`+0x59c`) adds the planet's kind 7 forced labourers (colony `+0x15c`
list) as the amount, onto the colony list, so each takes 5 unrest off.
The forced labour lottery never gives a planet kind 7 labourers (their
weight is always 0; see [`forced-labour.md`](forced-labour.md)), so this
never applies either. The rest of `0x699630` sums the regions' slot 3
values for a report to the local player.

### Piracy (7.4, 2026-12-17)

`tSystemImp` slot 17 (`0x6da8d0`) works out an empire's side of a system:

* **Piracy** (slot 102, `0x6da800`): slot 19 kind 3 over its planets
  (`0x698d70`) and their regions (`0x6be100` kind 3: 1 for a region with
  `2 x people > 1`), so the regions with more than half a unit of
  people, plus the system's ` mPiracy` modifiers, times their
  multipliers. No file sets ` mPiracy`.
* **Security** (slot 18, `0x6da9e0`, cached while `+0xec` is set): slot
  105 (`0x6dab20`) is the hull sizes of the system ships (slot 106,
  `0x6dabe0`, the `+0x94`/`+0x98` list; `0x49f0f0` is the hull tech's
  last two digits plus one) and each planet's slot 18 (`0x697f30`):
  the hull sizes of its own ships (slot 60, `+0x194`), its ` PlanShld`
  (slot 57) over 10 and its ` MisBase`, `FireBase` and `FightBas`
  counts (slot 58 with every bit). Slot 18 then adds, for each task
  force at the star whose owner is the system's, the hull sizes of its
  ships of missions under 7 (`0x49e2b0`, `0x499a10`). The star's list
  (`0xe4`) holds no task force between stars, so one passing through
  does not count. Nor does one away on an Antaran expedition, which is on
  its empire's own list (`+0x274`): the saves' own figures (`+0xc0`) leave
  it out ([plan](../plans/ching-revolts.md), protocol 111).
* Ships finished this turn count: the original spends and finishes what
  was paid for in the step after the orders (`0x4ac530`), before the
  ageing step's production and unrest. Khanvonno's turn 31 shows it: a
  system ship finished at star 33 kept its piracy at 0.
* `piracy - security`, held to -99..99, is kept at `+0xb8`; above 0 and
  from turn 2 it is cause 2 on the system's list, so every region there
  gets `3 x` it.

In the long game, Aequaanor's home system lost its six system ships in a
battle on turn 60; with 33 peopled regions its piracy rose to about 30
and every region there gained about 90 unrest, which threw most of them
into revolt for 15 turns. The port counts the ships after the turn's
battles (counting them as the turn began put the long game's gross,
taxes and treasury further off: 89, 108 and 41 of 654 against 91, 110
and 42). The sum of each empire's regions' unrest matches the next save
for 126 of the 654 empire turns, against 60 without piracy.

* Shields and bases finished this turn count as well: Tarsin IV's fighter
  base of turn 200 to 201 took its 3 unrest off the system at once. With it,
  2087 of 2260 planets of turns 200 to 205 have the save's unrest (2052
  before; [plan](../plans/9.8-unrest-turn-202.md)).

**In the port**: `crate::piracy`, applied with the planet's unrest.

### Tax unrest (`0x685620`, called each turn from `tPlanet` slot 48)

1. `normal = GovtTaxPercents["Total Tax Percent"][government]`
   (35 for most governments, 37 Monarchy, 40 Constitutional Monarchy and
   Unification, 30 Republic and Hive), the government being empire slot
   95 (`+0x90`).
2. `gap = round(planet_tax_rate x 100 - normal)` (round half away from
   zero), where the rate is planet slot 40: the planet's own rate plus the
   system's and the empire's.
3. `unrest = schedule(gap)` from `UnrestTaxMod` (`0x685070`). Each band
   between two keys is charged at the value of its outer key, like tax
   brackets:

   | Tax points over normal | Unrest per point |
   |---|---|
   | 0-5 | 6 |
   | 5-10 | 10 |
   | 10-20 | 20 |
   | 20-40 | 40 |
   | over 40 | 80 |

   Below normal it mirrors: 0 to -5 gives -3 per point, -5 to -10 gives
   -12, -10 to -20 gives -20, -20 to -40 gives -40, below -40 gives -40.
4. Positive: `MdUnrest + unrest` tagged `HighTax`. Negative:
   `MdUnrest - |unrest|` tagged `LowTax`. Both go on the planet's colony
   list (`colony + 600`).

With the viceroy aiming for the normal rate plus `UnrestTaxAdjustment`,
the two settle together: at unrest 0 it allows 2 points over, which costs
12 unrest, which allows only 1 point over (6 unrest), where it stays.

Example: 10 points over normal costs 5 x 6 + 5 x 10 = 80 unrest points.

**How fast high taxes end an empire** (QA, 2026-12-26; the code of
`0x685070`, `0x685620`, `0x69c8b0` and `0x6aeca0` read again). `UnrestCheck` has
no row above 145 but the last, and that row's every cell is at least +1. So once
a region's unrest is over 145, its state goes up on every roll, and a content one is
in revolt after four turns at the latest. In QA's game the empire's rate went to
30% and the systems' to 20%. With the planets' own 19% that is 69%, 34 points
over normal: 840 unrest, twice (the list is filled twice a turn, `produce`), so
about 1,650 in each region, and 6,500 on the planet whose own rate was set to 45%.
The viceroys take 1% a turn off, which changes nothing. The orders ran in the turn to 87. One planet left on 88, two on 89, one
of them the capital, and the last six on 90, when the empire died of reason 1. The
port replays all of it by these rules. Everything else on those planets came to
some tens of points, so the unrest budget (put at 0 in the same turn) made no
difference.

The player is told each turn: `Unrest1` to `Unrest3` for a planet whose worst
region is in that state, nothing for one in revolt, `RevoltDestroyBuildings` for each
planet whose revolts wrecked something (8 of them on turn 88), and
`RevoltPlanetLeft` as a planet goes. They come after the turn's research,
building and battle lines, so they can be below what the SitRep first shows. The
original has no warning that the empire itself is about to fall. The lines of
the last turn are not seen: the end game screen comes instead.

### Oppression (same function, per region)

For each populated region of the planet:

```
pref = Oppressometer[race kind][government] + sum(OptOpres modifiers on the region)
d    = (pref - empire_oppression_setting) / UnrestMisc[OppressometerGood].Entry1   (Entry1 = 1)
d > 0 (oppressing less than the race likes):  MdUnrest + d x Amount   (Amount = -10), tag OppGd
d < 0 (oppressing more):                      MdUnrest - d x 10,                    tag OppBad
```

The race here is the region's own people's, and so are the `MdUnrest`
entries of its race row and the food whose lack makes it restless (pass
166, [`economy-turn.md`](economy-turn.md), "Whose race counts").

So each step of oppression below the race's preference removes 10 unrest
and each step above adds 10. The race kind is region slot 20 (`+0x18`),
capped at 20 (`0x92841c`); the empire's setting is empire slot 100
(`+0x200`), which starts at `Oppressometer[species][government]`, so an
empire's own species starts with no oppression unrest. The entries go on
the region (region slot 82).

### Government change (`0x6853b0`, `0x685450`)

Changing government sets the new government, resets a turn counter and
records whether the old and new governments are in the same *series*. The
series are hard-coded (`0x928348`): Unique; Despotism, Monarchy, Oligarchy,
Constitutional Monarchy; Corporate, Democracy, Parliamentary, Republic;
Hive, Unification. For the next five turns every planet gets `GovChange`
modifiers: `MdUnrest += 10, 8, 6, 4, 2` within a series, or
`30, 25, 20, 15, 8` across series.

Each turn `tEmpire` slot 47 (`0x685450`, pass 88) clears the empire's
own modifier list (`+0x54`) and adds, in order:

* `SpeciesGType` for the empire's species family (slot `0x174`) and
  government (`+0x90`) (`0x95a9e0`, 11 lists a row);
* `EconSettingMods` for the war footing (`+0x14c`) (`0x95bf88`);
* `AgentOppress` for the oppression (`+0x200`, rows 0 to 10)
  (`0x95bfc4`);
* while `+0x94` is under 5, the `GovChange` cell for that turn and
  whether the new government is in the old one's series (`+0x98`); it
  starts at 5;
* for a slot that is not the local person and whose player type
  (`[0x9d8d94+4]`) is above 2, the `DifficultyModifiers` row for the
  game's difficulty (`0x9c7100`, 0 to 3; set from the new-game screen,
  `0x4be430`). So a person's empire under auto-run, whose type is 3 too, gets
  none, and that of a player who left a network game does, on the host
  ([who gets them, case by case](../plans/auto-run-difficulty-modifiers.md)).
  The port: `Empire::auto_run`, protocol 93.

It runs in the aging step after the events and the senate (see
`orders-espionage-aging.md`, step 14).

**In the port** (`government::empire_modifiers`, `Empire::government_effects`,
refreshed with the leaders', laws' and events' each turn): the footing is
`Empire::war_footing` (pass 89, `ai.md` "The war footing").

**Changing government** (pass 105). Order 1 (`tEmpire` slot 1,
`0x674c30`, case 1) calls `0x6853b0`: when the new government differs,
it is stored at `+0x90`, `+0x98` is set to 1 when the new government's
series (`0x928348`: 0; 1 to 4; 5 to 8; 9 and 10) differs from the old
one's, else 0, and the counter `+0x94` is set to 0. The empire's turn
(slot 44, `0x6736f0`) adds one to `+0x94` near its start, after slot 47
has read it, so the five `GovChange` cells apply on the turn of the change
and the four after it: `+10, +8, +6, +4, +2` within a series and `+30,
+25, +20, +15, +8` across. `GovChange` keeps its strings at `0x95c078`,
five a row (`SameSeries`, then `DiffSeries`); the `HFOGfactor` column is
not read here. The counter starts at 5 (`0x685140`). Nothing in the order
checks which governments the race may choose. In the port: the
`SetGovernment` order (tag 47), `Empire::government_turns` and
`Empire::other_series`, `GovernmentTables::government_change`.

Orders 7 and 8 set the oppression (`+0x200`) and the slave oppression
(`+0x204`) as given. The port has them as `SetOppression` and
`SetSlaveOppression` (tags 48, 49), from 0 to 10 (`AgentOppress` has rows
0 to 10). Whether computer empires send orders 1, 7 or 8 is not traced. Computer empires
are those with `Controller::Ai`. The difficulty is `RaceRules::difficulty`;
at 4, past the four rows, nothing is added.

### Starting government and tax split (`0x685140`)

At empire setup the government is a weighted random pick among the
governments allowed for the race's government series (ranges hard-coded
at `0x9283a0`: 0 Unique only; 1 Absolutist, Despotism to Constitutional
Monarchy; 2 Representative, Corporate to Republicanism; 3 Collectivist,
Hive and Unification). A race with no series (`0xff`) draws from all
eleven.

* **Weights.** `SpecGovernment[species][government]`, read from the
  species family's row (corrected: not `SpeciesGType`, which holds
  modifier lists). Governments with a weight of 0 or less are left out.
* **The draw** (`0x420760`, the generic weighted list built by
  `0x4201c0` with its "squared" flag set) is proportional to the
  *square* of each weight, with one roll `[0, sum of squares)` of the game
  RNG. Entries are inserted at the front of the list, so the roll walks
  the governments last to first. The list's two thresholds (a fraction of
  the average and a fraction of the largest weight, the latter parsed from
  the string `"0"` at `0x8f182e`) are both 0 here.
* **No liked government.** If the plain weights sum to 0, the series'
  first government.
* **Series.** The race record's byte `+3`, set from the `_GSeries=n`
  modifier (`0x6cb5c0`) of the race's default pick in
  `RaceGovernmentSeries`. `0x6c9410` builds a default race by applying,
  for every pick table, each column whose cell in the race's row is `0`
  or `R`; the race's row is its `Racemod` row plus 4 (after the
  `kUnicode`, `kUnicodD`, `Modifiers` and `Custom` rows). The port
  keeps these as `Race::picks` and adds them to the race's own
  modifiers (pass 124): mining, manufacturing (`CemprPop += 1` for a
  good one), research and the rest. A computer capital's cement in the
  saves is 4 per person where its race manufactures well, 3 for the
  person's average Humans. In the shipped
  data Humans start Representative, Klackons Collectivist, and Psilons,
  Meklar and Ithkul Absolutist.

Empire `+0x90` holds the government, `+0x94` is set to 5, and `+0x200` and
`+0x204` take `Oppressometer` and `SlaveOppress` for the species and
government (`+0x1fc` is set when the latter is -1, which is then
stored as 0). The three tax rates start at:

* empire (`+0xa0`, empire slot 39): `Empire Percent x Total Tax Percent / 10000`
* system (`+0xa8`, empire slot 88, which each system's slot 39 returns):
  `System Percent x Total Tax Percent / 10000`
* planet share (`+0xb0`): `Total Tax Percent / 100 - (empire + system)`
  (corrected: the empire and system parts are subtracted, `0x6f43f0`)

A planet's own rate (colony `+0x80`) starts at the planet share (empire
slot 89, `0x67db10`) whenever it gets an owner: settled, conquered or gone
over (planet slot 138, `0x693c90`, which makes the colony's record when
there is none and sets the rate either way), and for a homeworld when its
empire gets its starting government (empire slot 74, then planet slot 43,
`0x6937e0`). The viceroy moves it from there (below), from the turn after;
it gives no order while the game is made, so the first turn's saves hold
the share itself. (Corrected in pass 176: these notes had the rate start
at 0, and new games of the port taxed far too little at first.) Ported in
`GameState::new_rates` and `GameState::with_empires`.

## Government buildings (`tGovDEA`)

Government DEAs (`0x66bc60`, slot 4) have a *level* 1-5 from their
capacity and a *tax level* 1-5 from a second value (each truncated, minus
1, capped at 4, so they index rows Base, 2, 3, 4, 5 of the sheets). `n` is
the number of government DEAs the empire has, capped at 10.

```
eff    = (BaseEfficiency[Gov] + sum(GovEff)) x product(GovEff) x (area factor) x (planet factor)
govmod = Governmod["GovDEAUnrestReduction"][government]     (0.25 to 1.0)

planet:   MdUnrest -= GovUnrestReduce[level].Base x govmod + GovDimRet[n] x eff
          mTaxColl *= 1 + GovTaxMoney[taxlevel].Base x GovDimRet[n] x eff
System seat (if present):
          system MdUnrest -= GovUnrestReduce[level].System x eff x govmod      (tag SystSeat)
          system gTaxColl *= 1 + GovTaxMoney[taxlevel].System x eff
Imperial seat (if present):
          MdUnrest -= (GovUnrestReduce[level].Sector + .Empire) x eff x govmod (tag ImpeSeat),
          also pushed to every planet of the seat's system
          gTaxColl *= 1 + GovTaxMoney[taxlevel].Empire x eff
```

`tGovDEA` slot 5 does the same with `GovInfrastructure` and the
`Infrastr` multiplier. Pass 122 reads both slots exactly; see below.

### Government areas each turn (pass 122)

Empire slot 47 (`0x678210`, step 4 of aging, before the empire's turn
makes anything) runs every planet's slot 48 (`0x699bb0`), then every
planet's slot 47 (`0x699cf0`). Planet slot 48 runs each region's slot 86
(`0x6c0000`), which sets region `+0x40` to 1 and runs each area's slot 5.
Planet slot 47, for an owned planet, runs each region's slot 85
(`0x6c0040`): `0x6bd590`, then each area's slot 4. Each push goes onto a
list (slot 200 of the planet, the system or the empire): a planet's
lookups (planet slot 46, `0x6a1f20`) read its own list, then its
system's, which read their parents'.

**Infrastructure** (`0x6bd590`, region `+0x40`, which region slot 10
returns and every area's efficiency multiplies by): region `+0x38` (1)
plus the region's `Infrastr` adds, times its `Infrastr` multipliers. It is
compared with `3 × +0x38` and the answer dropped, so nothing caps it.
Saves keep it (the region's three fixed values after `+0x30` are `+0x38`,
`+0x40` and `+0x48`); the person's capital in the samples holds 1.13 from
turn to turn, a computer's 1.120 then 1.123.

**Levels.** Slot 18 (`0x66b2a0`): `(BaseCapacity[Gov] + GovCap adds) x
GovCap multipliers x staffing (+0x28)`, plus the forced labourers' bonus.
Slot 44 (`0x66b3a0`): the same with `CorrCap` and without the staffing.
Each is truncated, less one, capped at 4.

**Slot 5** (`0x66b730`), with `eff` the area's efficiency (`0x669a70`:
`BaseCapacity` row `Extra` with `GovEff`, times region slot 10 and the
rest), `l` the slot 44 level (compared unsigned, so under 0 is 4) and
`n` the planet's government areas (colony `+0x208`, counted by each
area's slot 3 when the region rebuilds its list, cleared by planet slot
49), at most 10:

```
planet:  Infrastr *= 1 + GovInfrastructure[l].Base x eff x GovDimRet[n]
SystSeat: system Infrastr *= 1 + GovInfrastructure[l].System x eff
ImpeSeat: system Infrastr *= 1 + (Sector + Empire) x eff,
          and the owner's systems one link away, off-road ones too
          Infrastr *= 1 + GovInfrastructure[l].Empire x eff
```

The efficiency here reads region `+0x40` as 1, which `0x6c0000` has just
set, and the planet's work factor (slot 136), which is what moves a
planet's infrastructure from turn to turn: it compares the people employed
last turn with the people there now. Pass 122 read last turn's
infrastructure instead and gave the seat's own planets the one-lane step;
pass 168 corrected both, and 49 of 52 planet turns in the autosaves match
exactly (5 before).

**Slot 4** (`0x66bc60`), with `eff = (BaseCapacity Extra + GovEff adds) x
GovEff multipliers x region slot 10 x the gravity's efficiency
(0x6692e0)`, `govmod = Governmod` row `GovDEAUnrestReduction` for the
owner's government (`0x686b30(government, 1)`), `lv` the slot 18 level
and `tl` the slot 44 level (each part skipped when under 0):

```
planet:   MdUnrest -= GovUnrestReduce[lv].Base x govmod x GovDimRet[n] x eff
          mTaxColl *= 1 + GovTaxMoney[tl].Base x GovDimRet[n] x eff
SystSeat: system MdUnrest -= GovUnrestReduce[lv].System x eff x govmod
          system gTaxColl *= 1 + GovTaxMoney[tl].System x eff
ImpeSeat: system MdUnrest -= (Sector + Empire)[lv] x eff x govmod,
          and the owner's systems one link away, off-road ones too
          MdUnrest -= GovUnrestReduce[lv].Empire x eff x govmod
          empire gTaxColl *= 1 + GovTaxMoney[tl].Empire x eff
```

The area keeps the unrest it took off at `+0x40` and the infrastructure it
added at `+0x48`.

Every step rounds down, so the order counts: the `GovEff` multipliers take the
infrastructure first, and the base and adds take that (`0x66bdce`,
`0x66bde3`). Until 2026-12-24 the port took the base first, which left
`gTaxColl` one or two raw units high and some planets' tax 1 AU over the
save's (Achird 1, 3 and 5 of KLACKON's turn 200).

**In the port** (`moo3_sim::gov_areas`, run from the economy turn before
any planet's turn): `Region::infrastructure` holds region `+0x40`,
imported from saves, and the ledger multiplies by it. Pushes go to the
planet, the owner's side of the system (`tSystemImp`), the owner's systems
one link away, or every planet of the owner, which is what each list
reaches.

**How far one link goes** (plan 9.65). The capital's two loops (slot 5
`0x66bb4c`, slot 4 `0x66c63a`) take every link in its system's list (slot
17) and ask only for the far end (link slot 16), so off-road links and
wormholes count. The military and recreation loops (`0x66d8ea`, `0x66db89`,
`0x66e866`, `0x66eaa9`) first ask link slot 15 and skip an off-road link;
a wormhole answers 0 and counts. Until 9.65 the port used star lanes alone
for all of them. In KLACKON's game that left systems 15 and 83, both
off-road from the capital, 4% short of infrastructure. With it 12,340 of
12,617 regions agree with the save to 0.01 (11,776 before).

**Labourers in these areas** (plan 9.65). Each adds a tenth of the empire's
slave oppression to an area's capacity (`0x66a790`), and so may raise its
level. Until 9.65 the port gave these pushes (government, military and
recreation areas') no slave oppression, so labourers did nothing here.
They are the labourers of before the turn's forced labour: slot 47 runs for
every empire (`0x4ac140`) before any empire's turn (slot 44, `0x6838d0`)
gives and takes any. On turns 196 to 200 of the KLACKON game and the
install's early saves, regions whose infrastructure is within 0.01 of the
save went from 10,577 of 12,617 to 11,340 with the slave oppression and
11,776 with the earlier labourers too (`tests/original.rs`,
`saved_infrastructure_goes_by_last_turns_labourers`). On the saves of turns 1
to 10 alone, 905 of 998 do: some home planets come out 0.01 short in every
region at once, on some turns and not on others. That was the port counting the
areas a third time (below).

**What was destroyed counts once more** (2026-12-31,
[plan](../plans/late-infrastructure.md)). A destroyed building or area is only
marked (building `+0x1c`, area `+0xc`) and goes as its planet's own turn starts
(`0x6a5760`, region slot 65 `0x6c12c0`). Empire slot 47 runs before that and does
not look at the mark:

* Slots 86 and 85 run slot 5 and slot 4 of every area, so a destroyed government,
  military or recreation area gives its share once more. Its buildings no longer
  work and give nothing (building `+0x1d`), so its level is the lowest.
* Slot 5 and slot 4 look for a seat among all of an area's buildings (building slot
  4), so a destroyed `SystSeat` or `ImpeSeat` still gives its system or sector share.
* Region slot 87 (`0x6bff60`) puts every region building's values on the region's
  list, so a destroyed `SanInfra`, `TransInf`, `PowerInf` or `CommInfr` still gives
  its `Infrastr` +0.25.

A seat lost because its planet changed hands (`0x6a2eb0`) is marked and cleared
in one step and gives nothing.

**The work factor is read once a turn** (`0x698ba0`, colony `+0x1f8`). Only planet
slot 9 (`0x693430`) sets it back to -1; slot 49, which clears the lists for the
second count, does not. On a planet with a government area the first count reads
it, in the step after the orders (`0x4ac530`), so a planet bombed in that turn's
battles still works by the people it had before them.

In the port: `planet_buildings::with_fallen` and `with_ruined_buildings`, and
`homeworld::Factors`, which the spending hands on to the ageing. Until network
protocol 139 the port dropped what fell at once, read the factor after the
battles, and counted the areas a third time to plan the planets' gifts, by who had
worked in the turn itself; the regions kept that figure. In version 1.3 what falls
is gone at once (original bug 231, plan row 10.31).

## Tax income (`tPlanet` slot 41, `0x6b4ab0`)

Slot 41 is shared by planets, systems and sectors: it first runs slot 41
on the unit's children (`+0x0c` count, `+0x10` list), then:

```
income = (gross_product x rate + other x rate)
         x product(mTaxColl) x product(gTaxColl from the system and empire)
```

* `gross_product` is `+0x34` (for a planet, slot 22; see
  [`economy-turn.md`](economy-turn.md)), and `rate` is the unit's slot 39:
  for a planet its colony's rate (`+0x80`), for a system the empire's
  system rate, for a sector 0.
* `other` is `+0x38`, the sum of the children's slot 23 (`0x6b4a60`). A
  planet has no children in this sense, so it is 0 for planets so far.
* Each product is the integer times the rate's raw value (`0x6f47f0`), so
  no rounding happens before the multipliers. The result is truncated.
* It goes to the unit's tax recipient (`+0x1c`): its slot 288 gets the
  amount and its `+0x30` grows by it. **For a planet the recipient is the
  planet itself** (`0x693500` sets `+0x1c` to the planet), so a planet's
  own tax is its own budget (planet slot 288 adds it to colony `+0x88`;
  see planet spending in [`economy-turn.md`](economy-turn.md)). PR #30
  sent it to the treasury; that was wrong and is fixed.

The empire's own slot 41 (`0x678350`) does the same for its children,
then sets `+0x30 = round(+0x34 x empire rate) + round(+0x38 x empire
rate)` and passes it to empire slot 276 (`+0x9c += amount`, the
treasury). `+0x34` is the sum of its children's slot 22 (`0x6b49a0`),
which sums down the tree of sectors and systems to the planets' gross
product, so the treasury gets `round(total gross product x empire
rate)`; `+0x38` sums slot 23, which is 0 for planets. Ported as
`empire_taxes`.

Slot 77 alone calls slots 22 and 23, so both sums stand from the planets'
work until the empire's next turn, whatever planets it wins or loses
meanwhile. Slots 37 and 38 (`0x577000`, `0x576ff0`) only read them. They are
the empire's gross product for all that asks for it: what it can draw on
(slot 274, `0x677e20`), so its budget and the turns until its treasury runs
dry, the finance adviser's net, the top bar's estimate, and the worth of
trades and gifts. The saves keep both. In 818 empires of them the taxes
are exactly `round(+0x34 x rate) + round(+0x38 x rate)`, and in 19, which
had just won or lost planets, the sums are not those of the planets held.
Ported as `GameState::gross_product` (protocol 119,
[plan](../plans/revolt-turn-taxes.md)).

**The system's recipient** (pass 170) is a planet: the first the empire
has there (system slot 74, `0x6d9d60`, sets the system's `+0x1c` when a
planet joins and it has none). When that planet is lost, the first left
takes over (slot 15, `0x6d9d00`). So one planet in each system gets
`trunc(system's gross product x system rate)` on top of its own tax, in
its balance and its `+0x30`. Until pass 170 the port dropped this tax, and
home planets earned about a fifth too little. With it, 26 of 47 planet
incomes in the autosaves match to the AU (2 before). Ported as `system_taxes` and
`system::collector`. A save names the planet that collects: the
`reference` of the system's political unit, which `0x60d370` reads into
`+0x1c`. The import takes it (plan 9.65), and falls back to the first in the
empire's list when it names none. Before, the port always took the first.

Tax rates are stored in thousandths: orders 4 and 5 divide their argument
by 1000. Order 4 on a planet sets its colony's rate.

### The viceroy (`0x6436d0`, for each planet from `0x65c660`)

The planet manager sets every planet's tax rate, gated by planet slot 241
(whether the planet is managed). With rates in thousandths:

1. `current = trunc(planet rate x 1000)`.
2. `over = trunc(planet slot 40 x 1000 - Total Tax Percent x 10)`: how far
   the planet's total rate (its own plus its parents': system and empire)
   is above the government's normal total.
3. `allowed = UnrestTaxAdjustment(unrest) x 10`, where unrest is planet
   slot 179 truncated. `0x685020` returns the value of the first row whose
   key is at least the unrest, compared unsigned, and the last row's value
   otherwise. Shipped: unrest 0 allows 2 points over, 50 or more 4 under.
4. If `allowed < over` the rate drops by `min(over - allowed, 10)`;
   otherwise it rises by `min(allowed - over, 10)`: at most 1 % a turn.
5. Capped at 450 (45 %, `0x922e78`); no lower bound.
6. If the rate changed, order 4 with the new value.

**A kept order holds the viceroy back** (row 9.8). `param_2` is the
empire's AI (`tAICommerce`); its slot 7 (`0x61b550`) gathers the records
of type 4 whose target is the planet and the viceroy takes the last one.
A record is made when an order 4 that a person issued (order `+0x14` is
0) is carried out (`tAICommandOneArg` slot 11, `0x61ce10`, through
`tAICommerce` slot 4, `0x641f90`, which first drops an equal record for
the same target). Its fields (`0x6420d0`, from the table at `0x9c5300`):
`+0` the rate, `+0x34` set, `+0x40` a weight of `2 x (ruler's ability +
5)` (leader slots 19 and 21; 22 with no ruler), `+0x51` 10 turns. Each
turn `tAICommerce` slot 15 (`0x61b3e0`) drops records with under 1 turn
left, then takes a turn and 2 from the weight off each. With such a record:

- `step = min(10, max(0, 10 - ceil(weight)))` (`0x6f3bb0` rounds up);
  at 0 the viceroy leaves the rate alone.
- Otherwise it works as above with that step, and when the step is under
  10 the new rate stays within `step` of the kept rate.

So a rate a person sets holds for about five turns, then the viceroy
eases off it. The viceroy's own orders carry `+0x10` (the planet) and
make no record. The finance screen (`0x4225d0`) issues orders 4 and 5 at
the empire's own id, so those records in the saves (targets `0x0400002C`
and so on, weights 28 and 30) never match a planet; the planet screen
(`0x578ba0`) gives the ones that do.

*When they age* ([plan](../plans/kept-orders.md)): slot 15 is called from
`0x6737c4` (`tEmpire` slot 44) alone, once per empire in the galaxy's ageing
(`0x4ac190`), after the turn's orders and before the autosave. So a record made
this turn has 9 turns left in the next autosave, and the viceroys that run as
that turn opens read it so. Loading does not age them. One at 0 turns is saved
and read once more.

**In the port**: `empire.kept_orders` (`government::KeptOrder`), kept by
`SetPlanetTax` from a person and aged with the galaxy (`age_kept_orders`), and
`government::kept_step` into `viceroy_rate` (tests
`a_kept_tax_order_holds_the_viceroy_back`, `real_viceroy_switch`). Those in a
save from the original are read in (`original::kept_orders`). Because the rate is
stored as `n / 1000` truncated to 1/65536, it reads back one lower the
next turn, so the rate climbs by 9 thousandths a turn after the first.

**When a person's viceroys run** (QA, 2026-12-24;
[plan](../plans/econ-ai-same-turn.md)): with the rest of the person's own AI
player, as their turn opens (`0x4ac4b0`; `ai.md`, "When the AI runs"). Their
screens show the new rate for the whole turn, while the autosave, written from
the snapshot before it, holds the old one. On the KLACKON game Achird II to IV
are restless on turn 202: the screen says 17%, `AutoSave_00202` 18.9% and
`AutoSave_00203` 17.9%. A computer's viceroys run in step 2 of the turn. The
port does the same: `homeworld::run_viceroys` from `GameState::open_turn` for
people, `homeworld::produce` for computers (test
`a_persons_viceroy_answers_as_the_turn_opens`). The order the person gives in
the turn comes after the viceroy's and wins. Where in the AI player's run the
planet's money is counted against the new rate was not traced; the port moves
the rates last.

Planet slot 241 is the viceroy switch (planet `+0x178`, order 72; see
[`planet-governor.md`](planet-governor.md), "The viceroy switch"). Every
planet starts with it on. A person who switches it off sets the planet's
rate with order 4.

Ported in `crates/moo3-sim/src/government.rs`: the starting government,
the tax split, the viceroy (for every planet with the switch on, with
unrest 0) and planet taxes into the empire's treasury. Orders 72 and 4 are
`SetViceroy` and `SetPlanetTax`.

`InterestRateAdjust` is loaded by `0x6b3c80` into two vectors read only by
`0x6b4260` (which issues order 94, the timed-game adjustments to the
rates). The interest itself is in
[`economy-turn.md`](economy-turn.md), "Debt interest" (pass 103).

## Research

How points reach the fields of study first is in [`research.md`](research.md);
the projects below get what the fields leave over.

Each research project is a `tApplicationResearchProgress` object. Fields
(offsets): `+08` cost, `+0c` per-turn percentage, `+14` funding level,
`+18` points per turn, `+1c` points so far, `+20` overrun total, `+24`
overrun count, `+28` discovery chance, `+30` progress fraction that
triggers the next overrun, `+50/+54` the tech tag.

### Funding

Funding levels are a hard-coded table (`0x90e1a8`), matching `Fundlevel`:

| Level | 0 | Cancel | 1/4 | 1/2 | 3/4 | Full | Crash |
|---|---|---|---|---|---|---|---|
| Index | 0 | 1 | 2 | 3 | 4 | 5 | 6 |
| Funding % | 0 | 0 | 25 | 50 | 75 | 100 | 125 |

`points_per_turn = cost x percent_per_turn x funding% / 10000` (`0x55fd50`,
integer). Level 0 kills the project; Cancel stops funding. Changing from 0
to a funded level starts the project and records the turn's percentage.
Levels above 6 are clamped.

### Each turn and completion (`0x55e740`, `0x55ec90`)

The overrun rules and the completion bonus are in
[`research.md`](research.md) ("Application projects"), which corrects this
earlier pass: after an overrun the share a turn (`+0c`) is rolled again,
`+28` is the overrun roll, and the bonus is paid to the project's fields,
not to the next project.

### What a finished technology gives

* The tech's effects are added to the empire as modifiers. For `=`
  modifiers only the better of the old and new value is kept. Techs tagged
  `Achieve` apply their own modifier list instead.
* Ground-unit techs raise the best known infantry weapon, shield, armour
  and armour level (`InfoGdWp`, `InfoGdSh`, `InfoGdAM`, `InfoGdAL`).
* A `TechProjectComplete` (or `TechPositiveOverrun`) report is posted.

## Order (command) type names

Each object that orders can target has a dispatcher in vtable slot 1 that
switches on the order type. Unknown types fall through to
`tPoliticalUnit` slot 1, which only handles type 21. Found dispatchers:
`tEmpire` `0x674c30`, `tPlanet` `0x6a1af0`, `tSector` `0x6c41b0`,
`tSystemImp` `0x6daf80`, `tFlotilla` `0x49e0c0` (fleet groups),
`tCivRelationship` `0x5b3170` (diplomacy), `tIntelligenceOffices`
`0x689c40`. `tools/re/ghidra/Switches.java` lists every switch in the exe,
which is how they were found.

Arguments are written `a0..a4` (64-bit each), `buf` for a data buffer and
`obj2` for the optional second object. Names are ours.

| Type | Target | What it does | Name |
|---|---|---|---|
| 1 | empire | set government to a0 | SetGovernment |
| 2 | planet | region a0, DEA a1: set state byte to a2, clear its counter | SetDEAState |
| 3 | planet | region a1: call region setter with a0 | SetRegionUse |
| 4 | empire, planet | tax rate = a0 / 1000 | SetTaxRate |
| 5 | empire | second tax rate = a0 / 1000 | SetSecondTaxRate |
| 6 | planet | planet economy slider a0 = a1 (16-bit) | SetPlanetSlider |
| 7 | empire | empire setting at `+0x200` = a0 (feeds a per-setting modifier list each turn) | SetEmpirePolicy |
| 8 | empire | empire setting at `+0x204` = a0 | SetEmpirePolicy2 |
| 9 | intelligence | spending row a0 = (a1, a2) | SetIntelSpending |
| 10 | intelligence | one intelligence setting = a0 | SetIntelSetting |
| 11 | intelligence | cancel item a0 and refund its cost | CancelIntelItem |
| 12 | intelligence | choose target a1 (recomputes a derived value) | SetIntelTarget |
| 13 | intelligence | per-slot value a0 = a1 | SetIntelSlot |
| 18 | empire | research project a0: funding level a1 | SetResearchFunding |
| 19 | empire | two values stored at `+0x350` | SetEmpireValue19 |
| 20 | empire | empire method with obj2 and a0 | EmpireAction20 |
| 21 | any political unit | trade, through a jump table (issued by the AI commerce minister) | Trade |
| 22 | empire | empire setting a0 = a1 (`0x678d40`): 0 the war footing `+0x14c`, others `+0x20c`, `+0x208`, ... | SetEmpireSetting |
| 23, 24 | planet | planet economy values at `+10` / `+14` = a0 (24 falls through into 99's code: a missing `break` in the original, harmless because a one-argument order has no buffer) | SetPlanetValue |
| 25 | planet | add to the build queue of region a2, DEA a3 | QueueBuildDEA |
| 26 | planet | add to the build queue of region a2 | QueueBuildRegion |
| 27 | planet | add to the planet build queue | QueueBuildPlanet |
| 28 | intelligence | agent a0: order 2 (counter-intelligence) | AgentDefend |
| 29 | intelligence | agent a0: order 1, mission a1 | AgentAssign |
| 30 | intelligence | agent a0: order 3 (recall) | AgentRecall |
| 31-33 | empire | calls on the empire's AI record (31, 33) and diplomacy (32) | EmpireAI31-33 |
| 34, 35, 66-71 | empire | settings inside the AI ministries (`tAIEmpire`): priorities, plan entries, planet roles. The AI's own state changes go through orders too, so they replay identically in multiplayer | AIMinistry* |
| 36 | empire | planet a0: set empire flag to a1 (adds to or drops from a per-empire list) | MarkPlanet |
| 40 | empire | ship design (or tech) a0: byte flag = a1 | SetDesignFlag |
| 41 | empire | Orion Senate call `0x5c1600(a0)` | SenateAction |
| 42 | intelligence | recruit or train an agent (buffer), pay its cost | RecruitAgent |
| 43 | intelligence | cancel recruitment a0 and refund | CancelRecruit |
| 45 | empire | a0 = 0: clear, else set an item (a2, a3, a4) | SetEmpireItem45 |
| 46 | sector | sector method with a1, a2, planet a3, a0 | SectorOrder46 |
| 47 | fleet group | new orders from a buffer (creates the group's mission object) | SetFleetMission |
| 49 | sector | sector method with a name buffer and five values | SectorOrder49 |
| 52 | empire | delete ship design a0 (its slot is left empty) | DeleteDesign |
| 53 | empire | design or list item a0, mode 2 | DesignAction53 |
| 54 | empire | add ship design from a buffer (the `.shp` format) | AddDesign |
| 57 | empire | research school a0: slider a2, a3 = write the slider only (see research.md) | SetSchoolSlider |
| 58 | empire | research field a0: slider a2, a3 = write the slider only | SetFieldSlider |
| 59 | empire | slider a0 (< 10) = a2 | SetBudgetSlider |
| 60 | empire | slider a0 (< 4) = a2 | SetSlider4 |
| 61 | planet | three variants through a jump table on a2 (0-2) | PlanetOrder61 |
| 62 | planet | build-list edit, a2 picks insert / move / remove / other | EditBuildList |
| 64 | fleet group | add waypoint a0 (a0 < 0 clears the route) | AddWaypoint |
| 65 | system | a3 = 0: clear, else set with planet a2 | SystemOrder65 |
| 72 | planet | planet byte setting = a0 | SetPlanetSetting |
| 73 | fleet group | mission kind a0 at a planet a2 (`0x49bf50`); kind 1 settles it (see ships-and-task-forces.md) | FleetTarget (Colonize) |
| 74 | planet | per-index byte a2 = a0 | SetPlanetIndexed |
| 75 | system | per-index byte a2 = a0: 1 scraps that ship of the system's own at the turn (`+0xa4`, `0x6da450`; the FLEETS tab, see ui-layouts.md) | ScrapShips |
| 76 | empire | per-index byte a2 = a0: 1 scraps that ship in reserve at the turn (`+0x2ac`, `0x6777c0`; the FLEETS tab, see ui-layouts.md) | ScrapShips |
| 77 | fleet group | `+0x0a` = a0: 1 scraps it at the sector's turn (`0x6c34a0`, `0x49a400`; the FLEETS tab's SCRAP TASK FORCE, see ui-layouts.md) | ScrapTaskForce |
| 79 | fleet group | `+0x09` = a0: 1 disbands it at the sector's turn (`0x6c34a0`, `0x49c460`; see ai.md) | DisbandTaskForce |
| 80 | empire | local player only: a game-wide option byte | SetLocalOption |
| 81 | empire | object a0: byte = a1 | SetObjectFlag |
| 84 | empire | `0x675770(a0)` | EmpireAction84 |
| 86 | fleet group | disband the group's mission, return it to the empire | ClearFleetMission |
| 88 | diplomacy | relation entry a2 for empire a1: values a0, a4 | SetRelation |
| 89 | diplomacy | send a diplomatic message (buffer) | SendDiploMessage |
| 90 | diplomacy | add a proposal or treaty (buffer) | AddTreaty |
| 91 | diplomacy | casus belli: `CasusBel` modifier a0 against empire a1 | AddCasusBelli |
| 92 | empire | byte on a sub-object = a0 | EmpireAction92 |
| 93 | empire | split research total a0 again with the current sliders | SplitResearch |
| 94 | empire | surplus rate move = a0 (`+0x318`), debt rate move = a1 (`+0x320`), seen in the handler's code at `0x6754f7`; issued by `0x6b4260` when a turn ends | TurnTimeUsed (the port sends the segment, 1 to 10, and looks the moves up) |
| 95 | empire | empire method `+0x370` with a0 | EmpireAction95 |
| 96 | empire | set a flag | EmpireFlag96 |
| 97 | empire | empty handler | (no-op) |
| 98 | system | system display data from a buffer (star colour, class) | SetSystemDisplay |
| 99 | planet | read a buffer (probably a name) | SetPlanetText |
| 100 | any | the issuing player's slot is handed to the AI | HandToAI |
| 101 | planet | toggle planet subsidy; adjusts the empire's balance by the planet's amount | ToggleSubsidy |
| 102 | planet | byte on the planet's DEA plan = a0 | SetDevelopmentPlan |
| 103 | planet | region a0, DEA a1: counter = a2 and state byte = 1 | SetDEACount |

Still without a handler or a creation site: 0, 14-17, 37-39, 44, 48, 50,
51, 55, 56, 63, 78, 82, 83, 85, 87. Types 37-39 are built next to the
Senate code (`0x5c1d30`-`0x5c1f80`), 50 by `0x59deb0` and 78 by `0x59d7c0`,
so their handlers are probably in Senate and combat-scheduling objects that
use `if` chains instead of a switch. The scanner records type 0 for sites
where it could not read the type.

## What this means for the rewrite

* Unrest: one `MdUnrest` modifier list per planet, one tagged entry per
  cause, so the UI can show the breakdown like the original.
* Keep the tax-bracket schedule and the 2d15 bell curve exactly; they are
  what makes unrest feel like the original.
* Decide errata: military under-spending lowering unrest, Societal
  Corruption disabled, TechAdvance unrest missing.
* Research: integer cost, points and percentages, with the hard-coded
  funding table above.
* Orders: a Rust `enum Order` with one variant per named type, carrying
  object handles. The AI ministries' internal settings are orders too.

## Open items

* Who calls the unrest check, and how its result moves the state.
* Tech-advance unrest. (The interest rates are traced: see `economy-turn.md`, pass 103.)
* Handlers for the order types listed as still unnamed.
