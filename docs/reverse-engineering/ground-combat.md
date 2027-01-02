# Ground combat and bombardment (plan 5.2, pass 21)

First look, to scope the port. Nothing here is ported yet: the
simulation has no ground units, so there is nothing to fight with.

## Turn steps

From `tGameStateProcessGameTurn` (see `turn-and-multiplayer.md`):

* **Bombardment** (step 9, `bombDone`) only marks the step done; the
  bombardment itself is ordered during space combat (pass 43).
* **Ground combat set-up** (step 10, `0x4d2080` calls `0x59c270`): for
  each planet the ground combat list holds (`0x74`-byte entries, `+8` the
  planet's id), it asks the planet whether it has a colony (`+0x42c`) and
  walks its ground units (`+0x39c`). If any unit belongs to an empire
  other than the planet's owner (`0x59dca0`), the planet has a battle:
  a `0x310`-byte battle object is built from the planet (`0x596a40`),
  with each side's battle plan (`+0x1c`, `+0x3c`, from `0x595460`) and
  strength (object `+0xc8`, `+0x1b8`). Entries with no battle are
  dropped. Entries where the local player takes part are listed for the
  player to watch.
* **Resolve** (step 11, `0x59c5e0`): every battle whose empires are not
  human players (empire kind 2) is resolved at once (`0x595a50`), which
  sends a `tGroundCombatEvent` with both empires, the planet, the
  result (`0x599740` or `0x599750` by who attacks), three result bytes
  and two counts (`+0x68`, `+0x6c`).
* **Wait** (step 12, `0x59c8d0`): until every battle reports it is done
  (`0x5992a0`), the turn holds; this is where human players fight their
  battles.
* **Clean up** (step 13, `0x4d2100`, `0x59ca70`): battle objects are
  freed, and each empire's ministry AI is told (`0x654a30`, `0x6549d0`).

## Data

* `UnitValues`: upkeep and scrap value by kind (buildings, ships, armies
  in reserve and service, divisions, corps, spies, leaders) and the
  `Draft Pool` points each unit or building takes (infantry 1.1, space
  marines 1, armor 0.8, battleoids 0.6, ... and ship hulls by size).
* `AdvanceAfterCombat`: how far the attacker advances by result
  (`AttackerGains`, -4 to 15), `CasualtyRatio` and `StrengthRatio`
  (each -5 to 5 to a per-cent ratio).
* `BattlePlan`: a matrix of attacker plans (`A_MF` ... `A_AM`, 23) by
  defender plans (`D_MF` ... `D_AM`, 23).

## Unit stats (pass 22)

`GroundCombat.txt` (in `Spreadsheets.mob`) holds the unit stat tables.
Each has the same eighteen columns, which match the stat names the
original uses (`0x58d600`, eight-letter tags, indexes 0 to 17):
`Inititiv`, `TrgetPri`, `NumAttak`, `Accuracy`, `Evade`, `AttakStr`,
`GndArmor`, `Hits`, `Morale`, `Routs`, `Rally`, `VertRnv`, `NegNBCEn`,
`Strength`, `Mobility`, `Race`, `Class`, `Fortify`. A unit's stat is
read from a table of 18 shorts per row (`0x58d0e0`, row x `0x18` plus
the stat).

The tables are `UnitLevels` (Recruit to Elite, the base values),
`UnitTypes` (infantry, space marines, mobile, armor, battleoids,
militia, psyops, commandos, hackers, command centres, magazines), the
equipment tables (`Armor Level`, `Armor Material`, `Combat Shields`,
`Weapons`, `SpecialAttacks`), the battlefield tables (`Atmospheric`,
`Surface`, `Underwater`, `Underground`, `Environment`, `Gravity`,
`Terrain`, each from green to red), `Leadership` (0 to 10), `RaceTrait`
and `SpeciesModifier`. Values written `+N` add to the base.

The rows add up (`0x59e690`, pass 29): a unit's stat is its
`UnitLevels` row (experience, `+0x26`) plus its `UnitTypes` row (`+0x24`),
its `RaceTrait` row (the race's `GndCombt`, `+0x40`) and its
`SpeciesModifier` row (`+0x34`), plus, when its empire has a ground
equipment record (empire slot `0x3e4`), that record's rows of `Armor
Level`, `Armor Material`, `Combat Shields` and `Weapons` (in that order,
`+0`, `+4`, `+8`, `+0xc`). Each table is its own global (`0x97ee90`,
`0x97a000`, `0x9d8410`, `0x9c7330`, `0x9c5270`, `0x9c0448`, `0x9c0028`,
`0x97a020`). `0x59e7d0` then adds the battlefield (the planet's
`Atmospheric` to `Terrain` rows by the unit's `RaceTable` stat and
`gcRaceModifiers`), not ported yet. Experience points per level are 0,
10, 30, 60, 100 and 150 (`0x59f100`). Ported as `ground::base_stat`.
The `Weapons` table closes after its first ten rows; the fourteen rows
after `TableEnd` are not read.

`GCArmySize.txt` gives the units in a division, corps and army at each
experience level. The tech table rows for unit types (`GCUT...`) carry
each type's cost and the share of the garrison it may make up
(`Cost=20, MinRatio=0.20, MaxRatio=0.60` for infantry).

The moo3-data crate loads both files (`rules::ground`).

## Which troops an AI builds (pass 23)

`tEmpire` `0x67cbf0` fills eleven shares, one per unit type in the
original's order (`0x58d730` names them, `0x58d7d0` maps a name back:
infantry 0, marines 1, mobile 2, armor 3, battleoids 4, militia 5,
psyops 6, commandos 7, hackers 8, command centres 9, magazines 10). It
asks whether the empire knows each type's technology (`0x55be00` with
the tech's `Type_ID`: `Infantry`, `SpcMarin`, `Mobile`, `Armor`,
`Battloid`, `ComCntr`, `Magazine`, `Commando`, `Hackers`, `Psyops`).
Of the line units only the best counts: battleoids, else armor, else
marines and mobile infantry (each one known), else infantry. Every
known support unit is added. Each takes its `MilitaryAI.txt`
`TroopRatios` value (`0x686890`, an integer), and every share is then
divided by the sum, unless the sum is 0. This matches the sheet's own
comment. Ported as `ground::troop_mix`.

## The next troop to build (pass 24)

`0x62c3b0` (an AI ministry method; the empire is at `+0x28`) decides
which unit type to raise next. It counts the empire's units of each
type from three lists (`+0x1e8`, `+0x1ec`, `+0x1f0`; probably reserve,
service and production) and their total (`+0x1d8` to `+0x1e0`), gets
the wanted shares from the troop mix (`0x67cbf0`, empire slot 342) and
the types the empire can raise (from a planet, `+0x154` then `+0x46c`).
Each wanted, buildable type gets the weight `ceil((wanted - has) x 10 +
2)` (has = its count over the total, 0 with no units), at least 1, and
goes into the generic weighted list (`0x4201c0` mode 2: always a new
entry, at the front) with its squared flag set and thresholds `"0.2"`
of the average and `"0"` of the largest. The draw (`0x420760`) leaves
out entries whose squared weight is under `ceil(0.2 x average squared
weight)`, rolls the AI stream (`0x9d8ec8`) in `[0, sum)` and walks the
list front to back. It returns 11 when nothing can be built. Ported as
`ground::pick_troop` and `ground::weighted_pick`.

## Setting up a battle: militia (pass 25, ported)

The battle object's set-up (`0x596a40`) takes the planet's ground units
(`+0x39c` on the planet, each unit's empire at `+0x1c`) and splits them
into the defender (the planet's owner) and the first other empire it
meets. Then, for every region of the planet (`+0x1c0`, a count from
the planet's `+0x60` object) that belongs to the defender, is not of
kind 4 and has a map position, it asks the region for a militia count
(`+0xa4` with the unit tag ` Militia`, 4 and 1; rounded), and raises
that many militia units (type 5) in that region, all in one political
unit (`0x60` bytes) kept at `+0x234`. The planet's regions are its list
at `+0x100` (slot 112, `0x693df0`); the region class's vtable is
`0x92c6cc`. Slot 41 there (`0x6c0160`) gathers the region's own
modifiers for the tag, then its race's (`0x6cab60`), then the planet's
(`+0xb8`); `0x418440` multiplies the `*` and `/` ones, starting from 1.
The militia's group is made for the **attacker's** empire (`0x596c51`: `0x59d4d0` with
`+0x54`), so their strength and their fight go by the attacker's armor, shields and weapons
(original bug 198; before protocol 54 the port gave them the defender's, and
version 1.3 does again).

No shipped table has a ` Militia` modifier (`MilitiaU`, "Militia Units
generated", is a different tag, and no code reads it), so every
qualifying region raises one militia unit. The region test "kind 4" is
the unrest state at `+0x1c`: regions in revolt raise none. Ported as
`ground::militia`.

A ground unit (`0x4c` bytes, `0x59e3b0`) has its experience level
(`0x59f100`), its type at `+0x24`, its people at `+0x34` (species) and
`+0x38` (race), a flag at `+0x3c`, and at `+0x40` that race's `GndCombt`
value (`0x6cacb0`); it is named after its type and number ("Militia 1").
See "Whose units they are" (pass 177).
A ground force (`tGroundForce`, vtable `0x914bc8`, `0x59d4d0`) is an
army: its empire at `+0x1c`, its units listed at `+0x14`/`+0x18`. Each side's
battle values come from its empire (`+0x3e4`, four words, at `+0x60`
and `+0x150`), and the battle's own random stream is seeded from the
planet's entry in the game's seed table (`rng_seed` at `+0x18`). The
unit stat rows (`0x58d0e0`, stat 16 `Class` up to 9) and the support
row `GCUTSupp` are then listed for the battle screen.

## Ground equipment (pass 197)

All of an empire's ground units carry the same equipment, the best it
knows. The record is inside the empire (slot `0x3e4`, `0x67dcf0`, gives
`+0x2d4`): a row of `Armor Level` (`+0`), `Armor Material` (`+4`),
`Combat Shields` (`+8`) and `Weapons` (`+0xc`). A technology names its row
with `InfoGdAL`, `InfoGdAM`, `InfoGdSh` or `InfoGdWp`. When one that is
not an `Achieve` technology is learned, the end of `0x55ec90` raises the
record to that row if it is higher. An empire with none of them has row 0
of each: the first weapon, which still adds to a unit's stats, and no
armor or shield.

It counts everywhere a unit's stats are read: in battle, for the hits left
under bombardment, for whether a side can make vertical attacks, and in
the AI's reckoning of a force (`0x59e160`). New equipment reaches every
unit at once, wherever it is.

**An empire that broke away.** Founding one (`0x4adbf0`) copies what the old
empire knows but not the record, so it starts with row 0 of each and rises only
by what it learns itself. The setters (`0x59fae0`, `0x59fb00`, `0x59fb20`, `0x59fb40`) are
called by the constructor and the end of `0x55ec90` alone, and the copy of the
designs (`0x676e40`) does not touch the record. In 188 of the original's saves 1,924 of
2,019 records are what the empire knows; the other 95 are all of empires that
broke away. Neea has 0, 0, 0, 0 on turn 67 and 0, 2, 0, 0 from turn 73 on, by a material it
learned; what it knows would give 0, 2, 1, 1. The save has the record right behind the
designs (`Empire::equipment`).

In the port the equipment is worked out from the technologies known
(`research::Research::gear`, `ground::equipment`). Where the record is not that, the
empire keeps it (`Research::own_gear`, since protocol 157), in the hash and the
stored state only there. In a game of 1.3 none has one: its troops have what
their empire knows (original bug 234).

## Landing troops (pass 27; the handler is in pass 39)

Troops land through an event, `tLandGroundForceEvent` (vtable
`0x9000d8`, `0x14` bytes): `0x49b7e0`, a task force method, posts one
with the task force's id (`+0x5c`, `+4`) and the planet's id
(`0x692170`) when the task force carries ground forces (`+0x94` not 0)
and the planet has an owner (`+0x14`). Two places post it:

* the battle report after space combat (`0x43f3f8`, a "land troops"
  button, `BTRTROP2`), for task forces of kind 1 at the battle that
  carry troops: the player's own landing;
* `0x637770`, an AI method that walks a list of task forces and lands
  every one that belongs to the given empire (`0x49a520`) and is not
  finished (`+0x75`).

Planets with landed troops of another empire then take part in the
ground combat set-up of the turn (step 10). Fleet mission kinds other than 1 (settle)
are not used by `0x49c6c0`, so invasion is not a fleet mission.

## The ground combat data set (pass 28)

One loader (`0x58fbd0`) reads every ground combat file:

| File | Tables |
|---|---|
| `GroundCombat.txt` | the seventeen stat tables (`UnitLevels` to `SpeciesModifier`), then `UnitIcon` |
| `bonustables.txt` | `AttackingGrunts`, `AttackingVerticalGrunts`, `DefendingGrunts` (stat bonuses by battle plan) and `MiscParams` (per plan: `AMB`, `ACB`, `AXB`, `ASFD`, `DMB`, `DCB`, `DXB`, `DFB`, `DSFD`, `HOW`, `Initiative`, `Rounds`, `AAC`, `BG`, ...) |
| `gcRaceModifiers.txt` | `RaceModifiers0` to `2` (infantry, armor, battleoids by gravity, battlefield and terrain) |
| `Restrictions.txt` | `Selection_Restrictions`: per battle plan the leader level it needs, whether it is a vertical (orbital) attack, a success chance and an intensity |
| `AdvanceAfterCombat.txt` | `AdvanceAfterCombat`, `CasualtyRatio`, `StrengthRatio` |
| `BattlePlan.txt` | `BattlePlanMatrix` (attacker plan by defender plan) |
| `RadioShowTags.txt` | the battle report's text tables (`TextIntro`, `TextWinLoseDraw`, ...) |
| `GCArmySize.txt` | `FormationSize` |

The battle object keeps each side's battle plan at `+0x250` (attacker,
19 by default) and `+0x254` (defender, 41 by default); `0x5992xx` to
`0x5994xx` choose them. Plans are the `A_` and `D_` rows (`A_MF`,
`A_S` ...). The resolution itself, which uses these tables, is not
found yet: the tables are loaded into objects passed in `ecx`, so the
next step is to follow where those objects live.

## Opening a battle (pass 30)

Battle plans have fixed indexes (`0x58da30`): attacker plans 0 to 22
(`A_MF`, `A_S`, `A_MAS`, `A_VE`, `A_PA`, `A_SW`, `A_PR`, `A_HAR`, `A_EC`,
`A_AT`, `A_FL`, `A_MAN`, `A_LR`, `A_FE`, `A_RUS`, `A_SUP`, `A_TR`,
`A_DIV`, `A_SL`, `A_SD`, `A_RET`, `A_FW`, `A_AM`), then the defender
plans 23 to 45 in the same order with `D_FOR` after `D_SD` and no
`D_VE`. The defaults (19 and 41) are `A_SD` and `D_SD`.

`BattlePlanMatrix` is read (`0x58ebc0`) by attacker column, then
defender row, into bytes; a missing or empty cell is 100. `MiscParams`
(`0x58df70`) is read by plan name into 14 shorts per plan: `AMB`, `ACB`,
`AXB`, `ASFD`, `DMB`, `DCB`, `DXB`, `DFB`, `DSFD`, `HOW`, `Initiative`,
`Rounds`, `AAC`, `BG`; 0 where missing.

`0x597620` opens the battle:

* the battle's stream (`+0x18`) is seeded again from three bytes at
  `+0x278`;
* the attacker's share (`+0x88`) is the matrix cell for the two plans
  and the defender's (`+0x178`) is 200 minus it;
* rounds (`+0x26c`) are the two plans' `Rounds`, plus 1 for each side
  whose flag (`+0x260`, `+0x264`) is 1, at least 1; none when the
  attacker plans `A_S` or the defender `D_S` (surrender);
* the attacker acts first (`+0x268`) when the plans' `Initiative` sums
  above 0; at 0, two rolls of `[0, 11)` and the attacker first if the
  second is lower;
* `0x597410` then picks the battlefield region (pass 37), and the two
  plans' `BG` sum picks the battleground (`+0x40`): above 0 the
  attacker's `BG_Pref` (its species' `RaceModifiers0` row), below 0 the
  defender's, else none.

Ported as `ground::open_battle`; the tables load into
`GroundRules::plan_matrix` and `plan_params`. The rounds themselves
(`0x5997f0` to `0x599bb7`, `0x59ae30` to `0x59af50`, `0x59eac1` on)
are next.

## Choosing plans and a unit's battle stat (pass 31, ported)

* `0x5997a0` lists the plans a side may pick for the battle screen:
  attacker plans 2 to 22 and defender plans 25 to 45 (the fail and
  surrender plans are left out), each only when `0x58e620(1, plan)`
  (the `Restrictions` row: probably the vertical-attack column) is 0 or
  the side can attack from orbit (`+0x84`, `+0x174`).
* `0x59acf0` scores the plans for the AI: every allowed plan starts at
  0, a forbidden one at -500. Each plan loses (attacker) or gains
  (defender) its `AAC` value times 20, or times 80 when the local
  player is not in the battle. If the attacker's strength (`0x595460`)
  is more than twice the defender's, attacker plans gain `Rounds` x 5
  and defender plans lose it; the other way round when the defender is
  more than twice as strong. The scores are then freed without being
read (the loops over them are empty in the binary), so they choose
nothing: see pass 36.
* `0x59ea80` is a unit's stat in battle; see pass 34 below.

In the port (rechecked in plan 9.1): the plan list is
`ground::plan_allowed` (`0x5997a0`), with the vertical plans held back
by the ground combat window (`moo3-client/src/ground_window.rs`); the
scores need nothing, as nothing reads them; the stat is worked out for
`ground::Fighter` (`0x59ea80`, pass 34).

## The rounds (pass 32)

`0x599260` fights the battle: it opens it (`0x597620`), then runs
`0x597060` once per round while rounds remain and both unit lists
(`+0xc4` attackers, `+0x1b4` defenders) have units, then `0x5978a0`
wraps up (not decoded yet). All rolls use the battle's stream
(`+0x18`), half-open ranges.

A unit's battle stats come from `0x59ea80` (stat numbers as in the
tables: 0 `Initiative` to 10 `Rally`). Per unit: `+0x2c` hits taken,
`+0x30` shaken, `+0x31` routed, `+0x32` out, `+0x44` this round's
initiative. Each side's record (unit `+4`) counts the shots it fired (`+0x3c`),
misses at it (`+0x40`), shots at it stopped by armor (`+0x44`), wounds (`+0x48`) and
losses (`+0x50`).

A round (`0x597060`):

1. every attacker, then every defender, rolls initiative:
   `Initiative + [0, 100)` (`0x59f160`);
2. each side is sorted by it, highest first, ties keeping their order
   (`0x59b160`, an insertion sort);
3. each unit goes into its side's target pool `TargetPriority` times
   (`0x59f1b0`; an attacker whose `UnitTypes` class, read by its
   *level*, is 10 adds the defender plan's `ASFD`, which the shipped
   table never triggers);
4. the two sides act in turn, the higher initiative first and the
   defender on a tie (`0x596f70`). A unit acts if it is ready
   (`0x59ef60`) and its `UnitLevels` class, again by level, is under 10
   (always, as shipped). It draws a target from the other side's pool;
   if that target dies, every copy of it leaves the pool. The actor
   then goes into its own pool twice more;
5. units that are out leave both lists.

Firing (`0x59ee20`): for each of the shooter's `NumberOfAttacks`, roll
`[0, Accuracy + target Evade)`; under `Accuracy` hits. A hit rolls
`[0, AttackStrength + target Armor)`; under `AttackStrength` wounds: the
target is shaken and takes a hit, and is out once its hits reach its
`Hits`.

Ready (`0x59ef60`): out or routed units are not; a steady unit is. A
shaken unit rolls `[0, Morale + Routs + 10)`: under `Routs + 2` it
routs, else under `Morale + 3` it steadies and acts, else it is pinned
this round.

Rally (`0x59f000`, called outside the rounds): an out unit stays out;
the unit is steadied, and a routed one rolls `[0, Rally + n + 4)` and is
lost under `n + 4`, else it stops running.

Ported as `ground::ground_round`, `fight_ground_battle`, `Fighter` and
`Tally`, with the stats given by the caller.

## After the rounds (pass 33)

`0x5978a0` wraps the battle up:

1. both sides rally (`0x597850`, attackers first): each unit runs
   `0x59f000` with odds 5, or 6 when one side's flag (`+0x260`,
   `+0x264`) is set, or 8 when both are; units it drops leave;
2. the attacker's result (`+0xa0`, the defender's `+0x190` is its
   negative): -99 when no attacker is left or it planned `A_S`, 99 when
   no defender is left or it planned `D_S`; otherwise a score of
   * the `StrengthRatio` heading for attacker strength x 100 / defender
     strength (strength: the sum of each unit's `Strength` with the
     battlefield, `0x595460`), taking the heading of the last entry,
     from the first, whose cell is still above the ratio;
   * the `CasualtyRatio` heading likewise for (attacker wounds + 1) x
     100 / (defender wounds + 1), with "at or above";
   * plus 1 when `+0x268` is set, else minus 1;
   * plus both plans' `AAC` and a roll of `[0, 10)`;

   and the result is the cell of the first `AdvanceAfterCombat` heading
   at or above the score, else the last cell (positive: regions the
   attacker takes);
3. the winner of any regions takes them (`0x59afd0`): all it lacks if
   that is no more than the count, else outward from the battlefield
   region (`+0x270`), after then before it;
4. a side left owning no region loses outright (-99 or 99);
5. then the report ("You have gained [number] regions", "Your invasion
   has failed", ...) for the local player.

The three tables are (heading, cell) pairs read from `AdvanceAfterCombat.txt`
by `0x58f000` (row `AttackerGains`) and `0x58f1d0` (row `Ratio`); a
missing table or one with other than one row is a single (0, 0).

Ported as `ground::finish_battle` and `transfer_regions`; the tables
load into `GroundRules::advance`, `casualty_ratio` and `strength_ratio`.

## A unit's stat in battle (pass 34)

`0x59ea80(stat, foe)` starts from the unit's stat with the battlefield
(`0x59e7d0`). It then looks up the plan's row in `DefendingGrunts`
(`0x9d8b8c`) or `AttackingGrunts` (`0x9d9420`, and
`AttackingVerticalGrunts`, `0x9d91b0`, when the unit has `VerticalEnv`)
and, for some stats, `MiscParams` columns, but the disassembly shows
every one of those results is dropped: none reaches the total.

What does count:

* unless the foe has `NegNBCEnv` in any of its rows (`0x59ed30(12)`),
  each special attack the unit's side has adds its `SpecialAttacks` row
  (`0x9d7378`): nuclear (side `+0xd8`, row 0), biological (`+0xda`,
  row 1), chemical (`+0xd9`, row 2);
* for stats 0, 3 and 5 (`Initiative`, `Accuracy`, `AttackStrength`):
  the side's `+0x20`, `+0x24` and `+0x28` times the `UnitTypes` rows of
  PsyOps, Commandos and Hackers, less the foe side's `+0x2c` times the
  CommandCenter row, never below 0;
* the total is multiplied by the side's share (`+0x34`) and divided by
  100 (unsigned), except `TargetPriority` and `Hits`, which return the
  battlefield stat untouched.

Ported as `ground::battle_stat` and `BattleSide`.

## The battlefield (pass 35)

`0x59e7d0(stat)` is a unit's stat where it fights: its base stat
(`0x59e690`) plus four rows, when it is in a battle. Outside one it adds the
ability of the leader over its force instead, to every figure alike: the
force's `+8` (`0x59d7a4`) is its sector's second job (`tSector` slot 77,
`+0x68`, kind `0x1d`, so the Diplomatic ability table; `0x6c2700`). Only the
planet screen shows it (`ground::sector_leader`, `ground::force_stat`).

`gcRaceModifiers.txt` loads (`0x58e2c0`) into three tables,
`RaceModifiers0` to `RaceModifiers2` (`0x9c2a20`, `0x9c2a28`,
`0x9c2a18`): one row per species in file order, 22 columns by the
original's own order (`0x58e1b0`: `Zero-G` to `Crushing-G` 0 to 4,
`BG_Pref` 5, `Atmospheric`, `Surface`, `Underwater`, `Underground` 6 to
9, `Plain`, `Broken`, `Mountain` 10 to 12, the eight `Hostile_Reg_Elm_*`
13 to 20, `VerticalEnv` 21). Cells are ratings `Green0` to `Red5` read as
0 to 5 (anything else 0); `BG_Pref` is read as its battleground column
(an unknown word counts as `Surface`, 7); `VerticalEnv` is 1 for `Yes`.

The unit type's `RaceTable` (0 Infantry-like, 1 Armor-like, 2
Battleoid) picks the table (another value: every rating 0) and the
unit's species row (`+0x34`) the row. The battle object holds three
columns: battleground `+0x40` (6 to 9, from the `BG_Pref` of the
battlefield owner's species when the plans' `BG` sum is not 0), terrain
`+0x3c` (10 to 12: the battlefield region's terrain plus 10) and gravity
`+0x44` (0 to 4). Their ratings are rows of:

* the battleground's own table (`Atmospheric` `0x9c2a60`, `Surface`
  `0x9c7090`, `Underwater` `0x9c29f8`, `Underground` `0x97ad68`), when
  there is a battleground;
* `Terrain` (`0x9d8af8`);
* `Gravity` (`0x9c2a48`);

and a fourth row of `Environment` (`0x9c2460`) is the planet's rating
for the species (planet vtable `+0x5c`) less 2, at least 0, and one
better (less 1, not below 0) when the unit has `NegNBCEnv`.

Ported as `ground::field_stat` and `Battlefield`; the tables load into
`GroundRules::race_modifiers`.

## Setting a battle up (pass 36)

`0x59c270` looks at every planet with ground forces of more than one
empire and builds a battle object for it (`0x596480`, then `0x596a40`):

* `0x596930` records each region's terrain (region vtable `+0x20`) and
  owner (`+100`), and the share of regions not the defender's
  (`+0x304`);
* every task force's troops join their empire's side (`0x594d10`): the
  force goes on the side's force list, each unit on its unit list
  (`+0x74`) with its side record at unit `+4`;
* the defender raises militia (pass 25);
* each side copies its empire's ground equipment record (`+0x3e4`, four
  rows) to side `+0xc`;
* the battle's stream (`+0x18`) is seeded from three bytes of a
  1024-entry seed table (game data `+0x34`), at (planet id + 1) mod 1024;
* then, per side, `0x594ec0` counts the units (support counts at side
  `+0x20` to `+0x2c` by type 6 to 9; a line weight `+0x5c` of 7, 9, 15,
  15 and 25 for types 0 to 4; magazines add 50 less 10 times unit
  `+0x2c` to `+0x58`; `+0x30` when any unit has `VerticalEnv` by
  `0x59ed30`) and `0x595080` draws default orders on the battle's
  stream: the terrain column its species rates best (`+0x60`, 10 to 12,
  the first on a tie), its preferred battleground (`+0x64`), then rolls
  of `[0, 10)` for nuclear (on a 1), biological and chemical (both set
  off whatever the roll), the intensity `+0xd0` (high on 5 or more), and a plan of
  `[0, 15)` added to 2 (attacker) or 25 (defender);
* `0x59acf0` scores the plans but nothing reads the scores, so a side's
  plan stays the random one unless its owner orders another.

`0x59ed30(stat)` asks whether a unit has an ability: a non-zero `stat` in
its `UnitLevels` or `UnitTypes` row or in any of its empire's four
equipment rows (not its race or species rows).

Orders come back through `0x59c6c0`, one per empire and planet: the
side's plan (`+0x10`, `+0x14`), and for the defender the battle's seed
bytes (`+0xc` to `+0xe`); then the special attack flags (`+0x18` to
`+0x1a`) and two values (`+0x1c`, `+0x20`). Once both sides have ordered,
the battle is fought (`0x599260`) and the planet's record keeps the
casualty totals and a result of 2 (conquered), 1 (gained), 0, -1 (lost
ground) or -2 (repulsed).

Ported as `ground::makeup`, `has_ability` and `default_orders`. A side's
plan can be ordered with `GroundPlan` (kept on `Ground::plans` for the
turn's ground combat step; only the plans `0x5997a0` offers the side
count, the last one ordered wins). The rest of the order follows in
"What a side may order" below.

## What a side may order (pass 194)

The window is `GroundCombat_Phase2_Panel` in `GroundCombat.dat`
(filled by `0x442d60`; its Ready button is `0x441970`). It has the battle
intensity (`BttlIntB`: low 0, high 1), three weapons to authorize
(`WpnAuthN`, `WpnAuthC`, `WpnAuthB`: nuclear, chemical and biological),
the collateral damage (`ClltDmgB`: low 0, average 1, high 2; high is
chosen in the layout) and the battle plan (`BttlPlnB`). An older window
(`0x4e9730`, `0x4e8f80`) also sets the collateral damage's target class
(military, economic, civilian, environmental); in the shipped one nothing
does, so it is always 0, military.

Nothing asks for a technology: any side may authorize all three weapons.

**A plan's limits.** `0x58e8f0` loads `Restrictions.txt`
`Selection_Restrictions`, four values a plan: `Min_Leader`, `Vertical` (1
for `Y`), `Succeed` and `Intensity` (`Low` 0, `High` 1, `Either` 2; 0 for
another word or a missing row).

* `Vertical`: a side without a `VerticalEnv` unit that has such a plan,
  by order or by its own roll, fights `A_SD` (19) or `D_SD` (41) instead
  (`0x5992f0`, `0x5993a0`).
* `Intensity`: battle `+0x260` (attacker) and `+0x264` (defender) are the
  plan's own, or with `Either` what the order asks (`0x599640`,
  `0x5996c0`). High adds a round (`0x597620`) and makes routed units
  harder to rally (`0x5978a0`).
* `Min_Leader` and `Succeed` (shown as a chance by `0x599c60`) change
  nothing in the battle.

**The choice that is lost.** The order (`0x595a50`) takes the plan from
the battle but the intensity from the side's `+0xd0`, the even-odds roll
of its default orders (`0x595080`, the only place that sets it). The
window writes its choice to `+0x260` or `+0x264`, and the order's handler
(`0x59c6c0`) then writes the roll over it: original bug 67.

**The buttons themselves** always answer. A radio button let go sets its group's value (`0x700c80`, `0x700fb0`) and asks nobody:
the intensity's group has no callback, and nothing greys a button for a plan. Only picking a plan that fixes its intensity sets
the light back (`0x440690`). READY hands the lit one to `0x5995d0`, where a fixed plan keeps its own. Seen in the original for
both sides (2026-12-29): High lights on Limited Resistance, which fixes Low, and Low on the defender's Surprise, which fixes High.
After READY the whole box goes on answering and changes nothing.

**No one minds.** The help for the three weapons speaks of political
repercussions, and `0x5bed30` has the chances for `MoralOutrage` rows 2 to
4 (nuclear, chemical, biological): the people who live on the planet (slot 19),
twice and three times that, in a hundred, for one roll. They are not the people killed, as
this said until 2027-01-01. On the culprit's own planet the chance and the row's figures
are halved. Its only caller is a planet's destruction, with rows 5 to 7:
original bug 68. In a game of version 1.3 a ground battle asks it (`ground::anger`, plan row 10.16,
[plan](../plans/ground-weapons-1.3.md)).

Ported as `GroundRules::plan_limits`, `ground::usable_plan` and
`ground::high_intensity`, both used by `fight_invasion`, and the
`GroundWeapons` order (tag 78; `Ground::weapons` until the ground combat
step). A side that gives none keeps its default orders: low damage, and
nuclear weapons one time in ten. The order has no intensity, as it would
do nothing. In a game of version 1.3 READY orders the intensity too (`GroundIntensity`, tag 142;
`Ground::intensities`), and a plan that leaves it open is fought at the one ordered (plan row 10.14). The client's window for it and the plan is in
[ui-layouts.md](ui-layouts.md), "Ground battle window" (pass 195).

## The battlefield region (pass 37)

`0x597410` picks where on the ring of regions the battle is fought.
If the attacker (side `+0x54`) owns no region, every region is a
candidate and the attacker's species judges. Otherwise, with `+0x268`
clear, the candidates are the attacker's regions with a defender's
region on either side (region `i - 1` or `i + 1`, wrapping) and the
attacker judges; with it set, the defender's regions bordering the
attacker's, judged by the defender. The judge's species row of
`RaceModifiers0` rates each candidate's terrain column (terrain + 10);
the lowest wins, the first on a tie, starting from a rating of 99 and
region 0. The region goes to `+0x270`, its terrain column to `+0x3c`.

Ported as `ground::pick_battlefield` and `battleground`.

## The whole battle in the port

`ground::fight_invasion` runs one battle from the pieces above: count
each side, draw default orders (attacker first) unless the side has
its own, open the battle, pick the region and battleground, muster
every unit (`ground::muster`: base stat, battlefield, then battle stat,
kept twice when special attacks are in play so a shielded foe can be
faced without them), fight the rounds, finish, and hand over the
regions; a side left without a region loses outright. A unit's stats
against a given foe follow the original's foe argument: the shooter's
`NumberOfAttacks`, `Accuracy` and `AttackStrength` against its target,
the target's `Evade`, `Armor` and `Hits` against the shooter, and
everything else against the unit itself.

The original seeds the battle's stream from the planet's entry in the
seed table and again from the defender's order bytes. Every turn fills
that table with new bytes (`0x4ae660`, from `0x4d2390`), so each battle
of each turn has a stream of its own; the port gives it one
(`state.rng(GROUND, n)`), and nothing else depends on which (9.17).

## Bombardment (pass 38)

A bombard order runs through the planet: planet slot 316 (`0x6a5880`)
posts a `tBombardPlanetEvent` (vtable `0x91ebf0`, type `BOMB`/`PLNT`;
planet id, two values, the bombarding empire, a destroy flag and a
report flag), seeds a stream from the planet's entry in the seed table
(planet id mod 1024), and calls planet slot 317 (`0x6a5970`) with the
strength, the stream, the empire and the two flags.

`0x6a5970`:

* with the destroy flag the planet is destroyed (`0x6a27a0`, "We
  destroyed" / "They destroyed" reports);
* otherwise ("We bombarded" / "They bombarded"), if strength divided by
  the region count is 0 nothing happens; else each region takes that
  share (region slot 64, `0x6c0620`, below);
* then the troops on the planet (every empire's forces, planet slot
  `0x39c`): `N` units holding `S` hits left between them (`0x59f280`:
  base `Hits` less the unit's wounds at `+0x2c`), room `cap` = regions x
  (the last `GCArmySize` level's last column + 9; `0x58f820` on
  `0x9e3910`). Starting from `N`, `strength / 3` times the count loses
  `0.015 x count / cap` (fixed point); the hits dealt are `S x (N - count)
  / N`, truncated. They are split evenly over the forces, the first
  forces taking one more for the remainder; each hit goes to a unit
  drawn from the force (`[0, units)`) while the force has more than one,
  which takes a wound (`0x59ef20`: wounds + 1, removed when its hits left
  are exactly 0).

A region's share (`0x6c0620`, with a target class):

* targets and their weights: each of the planet's items (planet slot
  `0x398`) and the region's own (`+0x5c`/`+0x60`) not yet destroyed
  weighs its ` CollatSz` modifier (the region's own and those inside its
  two DEAs at `+0x64`, `+0x68` times the planet's region count), doubled
  when its ` CollatCl` is the target class; each of the three DEAs
  (`+0x64` to `+0x6c`) still standing adds 100 x regions to the total;
* the total, at least 1000 x regions, takes one roll of `[0, total)`
  per point of strength; the rolls are sorted and walk the targets by
  their running weight: each roll landing on a standing item destroys
  it on a `[0, 100)` roll under its ` CollatDs`; then each DEA (running
  weight + 100 x regions) whose items are all gone falls to each of its
  rolls one time in ten;
* people: `strength / 5` times the population loses `0.02 x population
  / max` (max: the region's room for the people living in it, slot 15
  asked with slot 20, not for the owner's race; `migration::rooms`), and
  is wiped out under 0.02; the dead and destroyed count go into an
  event against the bombarding empire (`0x5becb0`).

The item weights come from `CollateralDamage.txt` through the items'
modifiers. Destroyed buildings are only marked (building slot 6,
`0x6645d0`: destroyed and not working); an area's slot 22 (`0x66a350`)
marks it and all its buildings destroyed. The planet's next turn takes
them away (region slot 65, `0x6c12c0`, which also moves the second
general area into the first slot when the first goes).

Ported (pass 95) as `planet_buildings::collateral` for the buildings and
areas, which go at once rather than at the next turn, and
`ground::bombard_population` for the people. A bombardment aims at class
0 (both callers of planet slot 316 pass 0); a random event aims at its
own class. The battlefield region's collateral damage after a ground
battle follows (pass 96, below).

Wounds stay on a unit (`+0x2c`) between battles and bombardments; a
battle counts a unit out once its wounds reach its battle `Hits`.

Ported as `ground::bombard_troops` and `Trooper`; `fight_invasion` takes
each unit's wounds into battle.

## Landing troops and the battle list (pass 39)

A ground force (`tGroundForce`) is one empire's units together: empire
at `+0x1c`, units at `+0x14`/`+0x18`, and where it is at `+0x3c`/`+0x40`
(0 and a planet id, or 1 and a task force id; `0x59dcb0`/`0x59dcc0` set
them). A task force carries forces at `+0x94`/`+0x98`; what its ships
can carry (`0x462340` per ship still flying) caps them, and the last
units past the cap are dropped (`0x49ba50`). A task force whose mission
ends away from a planet hands its forces to the empire (`0x49a340`), or
refunds them (`0x49a400`).

Landing is `tLandGroundForceEvent` ('LAND' 'GFRC', vtable `0x9000d8`;
task force id, planet id), posted by the task force (vtable slot,
`0x49b7e0`) when it has forces and the planet has an owner: from the
battle report's land button (`0x43f3f8`) or the AI's invasion routine
(`0x637080`, `0x637770`: every task force of the empire at the planet).
Its handler (slot 11, `0x59f920`) does nothing unless the task force
exists and the planet is owned; then each force is placed on the planet
(`0x59dcd0`: it joins the planet's list, slot `0x39c`; a force of the
owner also joins the sector's garrison), the task force's list is
emptied and the task force disbands (`0x49c460`, "TaskForceDisband").

Placing a force not of the planet's owner registers the planet on the
galaxy's ground battle list (galaxy `+0x7c`, `0x59c140`: one 0x74-byte
entry per planet, appended once). Each turn the list is prepared
(`0x59c270`): an entry whose planet no longer has a colony or another
empire's force goes; otherwise the defender is the owner (`+0x13`) and
the attacker the last other empire found among the planet's forces
(`+0x12`), and a battle object is made for it. Each side's plan comes
back as an order (`0x59c6c0`: flags `+0x10`/`+0x11`), and when both are
in the battle runs and its result is kept (`+0x6c`: 2 conquered, 1
gained, 0, -1 lost, -2 repulsed). At the turn's end every entry's count
of turns (`+0`) goes up and its battle is deleted (`0x59ca70`).

Ported: `ground::GroundForce`, `Siege`, `place_force`, the forces on
`Planet::troops` and `TaskForce::troops`, and the `LandTroops` order
(the port also asks that the task force be at the planet's star, which
the original's buttons and AI see to).

## A battle's result on the planet (pass 40)

The battle works on the planet itself. Regions are the planet's (slot
`0x1c0` by index), each with its owner at `+8` (slot 100); handing them
over (`0x59afd0`) calls the region's set-owner (slot `0x68`,
`0x6bca90`), which also sets the region's unrest state: a region of the
planet's owner taken by another empire becomes Subjugated (5, or 0 when
it goes to nobody) and the planet is told (slot `0x420`); a region the
owner takes back, or a subjugated one of the owner's, goes to Unrest2
(2). A side left owning no region of the planet loses outright and is
marked beaten (`0x595400`); then each side's forces are brought up to
date (`0x5952b0`): units out of the battle leave their force, a beaten
side's forces other than the militia disband, and losses go into an
event against the other empire (`0x5becb0`). So besiegers who hold one region and
lose it are off the planet that turn, however many are left; they go to the reserve. The battlefield region then
takes collateral damage twice (region slot `0x100`, the bombardment
routine above) from each side's strength.

**Collateral damage after the battle (pass 96).** `0x5978a0` calls
the battlefield region's slot 64 (`+0x270`) once for each side, the
attacker (`+0x54`) first, on the battle's stream (`+0x18`), with no
empire for the event (-1). The target class is the side's `+0x6c`
(`0x595030`) and the strength `0x594fa0`: the shots the side fired
(its record `+0x3c`) times 2/3, 1 or 3/2 for the side's collateral
setting (`+0x68`) 0, 1 or 2, and 3/2 again for each special attack in
play (`+0xd8`, `+0xd9`, `+0xda`), in integers. Both values come from the
side's orders (the order's `+0x1c` sets `+0x68` through `0x595450`, its
`+0x20` sets `+0x6c` through `0x595440`); the default orders
(`0x595080`) set both to 0. Ported as `ground::battle_collateral`, run
in `fight_ground_battles` with the setting its side ordered (pass 194)
and class 0.

`tGroundCombatEvent` (vtable `0x914250`) is a side's battle orders: its
handler (slot 11) is `0x59c6c0`, which takes the plan and flags and runs
the battle once both sides have answered.

Ported as `ground::fight_ground_battles`, the turn's ground combat
step: each listed planet with a colony and another empire's forces has
one battle (the owner's forces and militia against the last other
empire's), regions change hands with those unrest states, survivors
keep their wounds, a beaten side loses its forces there, and a conquest
gives the planet to the attacker. The planet's rating for a species is its
climate class (`0x6b1430` over `0x6ca7d0`;
`population::climate_class`, 0 to 7, less 2 in the battlefield table).

### Whose region is it (9.17)

* **Every region of an owned planet has an owner, the empty ones too.** A new
  owner takes them all (planet slot `0x228`, `0x693c90`). In 84 of the
  original's saves, 15,264 regions on owned planets, no region is
  nobody's, 4,202 of them empty. So an invader has to win every
  region. The port counted an empty region as nobody's, and a colony with one
  settled region fell to the first region lost.
* **Militia** rise only in the defender's own regions (slot 100).
* **A conquered planet settles down.** A region taken in battle is Subjugated
  (5), which the unrest step leaves alone. The planet itself changes hands at
  the ownership check (`0x69c8b0`): when one other empire has every region, the
  old owner loses it (`0x6a2c40`) and the new one takes it (empire slot `0x168`,
  `0x6761d0`, then `0x693c90`), and `0x6bca90` turns a Subjugated region of the
  owner's to Unrest2. The port left it Subjugated for good.
* **A unit fights by its own species** in the `Environment` row (unit `+0x34`,
  `0x59e86b`), not its empire's. The radio report asks for the side's
  (`+0xcc`).
* Nothing new is built in a region an invader holds (`0x651800`, `0x64f7d0`).

Ported on the region itself (`Region::holder`, `held_by`), loaded from the
original's saves too. Until network protocol 88 the port gave a conquered planet
over in the ground combat step and kept back what would show of it
(`Ground::fallen`).

**When it changes hands (row 8.2, 2026-12-29).** Only the ownership check
(`0x69c8b0`, called by `0x403a50` late in the ageing step) gives a conquered
planet to its winner. The battle marks regions and nothing more. In between, the
planet is the old owner's in everything:

* Its income, upkeep, growth, unrest and migration of that turn are the old
  owner's. Its queues, orbitals and seats of government stand until the check, and
  the war loss is worked out then, with the value the planet has then.
* The old owner's capital is still the capital at the capital check of the ground
  combat step (`0x6549d0`), so an empire that lost it is without one until its
  computer player next runs (`0x654780`), or the person's turn opens.
* A planet whose *first* region an invader holds gets no other check: it does not
  revolt, die out or stop being a migration target until the invader has all of it
  or is gone (original bug 214). Version 1.3 makes those checks all the same
  (plan row 10.31).
* A region that empties keeps its owner while the planet has one (`0x6be030` looks
  at planet `+0x14`). The port gave an emptied region back to the planet's owner,
  so an invader could lose what it held and a won planet was not wholly won.

Ported in `breakaway.rs` (`GameState::revolts`, `conquer`) and
`migration::add` since protocol 89; `PastRules::conquests_in_battle` is the
older rule. Set against the original's saves of turns 202 and 203 (Pinell IV,
QA's KLACKON game, probe `pinell_iv_falls_again`): the planet's product on the
turn it fell is 288 in the original, 235 to 311 over four seeds here, and was 1,198
to 1,258 before. The winner's taxes are now those of a turn without the battle.

**What such a region earns.** The planet's sums take every region: none of
them asks whose it is (region slot 25 is asked only by the scrapping step
`0x6a4580`, the growth spill `0x6b6340`, the claims `0x6ad7d0` and the
scanners). A region's modifiers are its own, its people's and then the
planet's and its owner's (`0x6c0160`), never the invader's. So it counts as
the owner's, under the Subjugated penalties, as in the port. The invader's
own technologies count in two places, which the port gives the owner's: the
climate class in what the region can hold (`0x6bccc0` asks slot 15 for the
region's empire, whose `TFormRin` and moons' share that is) and how far its
farms reach (`0x6c04e0`, `BioHRing`). Both are a class or two for the few turns
until the planet falls or is won back.

## Forming forces and the unit pool (pass 41)

An empire keeps the ground units that are in no force in a pool
(`+0x2b4`/`+0x2b8`, a list with holes: empire slot 231, `0x676880`,
fills the first empty slot, else appends). Forces are made by orders to
the empire's sector (`tSector`, dispatcher `0x6c41b0`):

* order 49 (`0x6c3d30`, slot 75) makes an empty force (`0x59d4d0`, a
  `tGroundForce` of 0x60 bytes) in the first free place of the sector's
  force list (`+0x7c`/`+0x80`), on a planet or aboard a task force, and
  places it there (`0x59dcd0`, so a force on another empire's planet
  starts a ground battle); the AI issues it through `0x6c3ec0`. Its
  three bytes are the unit type the army was built around (`+0x1d`),
  its experience row (`+0x1f`) and its level (`+0x1e`: division 0,
  corps 1, army 2), which sets what its units cost a turn (`ai.md`,
  "Ground unit upkeep");
* order 50 to the force (`tGroundForce` dispatcher `0x59d6a0`) takes
  pool unit a0 (empire slot 233, `0x676820`: only when the unit's
  regroup count `+0x2a` is 0; the slot is emptied) and adds it to the
  force (`0x59de30`);
* order 78 to the force marks it to break up at the end of the turn
  (`+0x45`; the sector's turn, slot 45 `0x6c34a0`, then calls
  `0x59d920`);
* order 46 makes a task force with a mission at a planet (`0x6c3640`).

Breaking a force up (`0x59d920`) sends every unit still in the fight
back to the pool with a regroup count of 5 (`0x59f8d0`) and reports
"GroundForceDisband" to its owner. Each empire turn (slot 44,
`0x6736f0`) takes one off every pool unit's wait near its start
(`0x59f8b0`) and one more near its end, where the units train
(`0x59e560`). So the wait goes 5, 3, 1, 0 (original bug 146; in version 1.3 it goes 5, 4, 3, 2, 1, 0), and a unit
recruited by that turn's planets (`0x6b5010`) trains on the same turn, once:
the pool's loop near the turn's end (`0x6738fb`) is the only call that
trains pool units, so a new unit is a recruit with 5 points until the next
turn makes it a regular. Nothing ties a
pool unit to a place: a unit can join a force anywhere.

Ported: `Empire::troop_pool`, `Trooper::regroup`,
`ground::return_to_pool`, `disband_force`, `take_from_pool` and
`regroup_pool` and `train_pool` (run in the galaxy's aging step), and two orders that
each make a force and fill it from the pool (the player picks the units
on the ground force screen, see `ui-layouts.md`): `LoadTroops` (aboard one of
the issuer's task forces) and `GarrisonTroops` (on one of its
colonies). A side beaten outright in a ground battle now breaks its
forces up into the pool instead of losing them. Order 78 is ported in
pass 85 (`BreakUpForce`, see `ai.md`, "Garrisons"). Not ported yet: the
espionage effects on the pool (`0x67bba0` to `0x67be80`).

**What a task force carries** (`0x49ba50`). Its room is the sum, over
the ships in its three rings, of each ship's design `  TrpCap` total
(`0x462340`, `0x49f380`; a ship whose design is gone counts 0 and is
marked dead, `0x462410`). Troops past the room are deleted, from the
last force's last unit backwards; forces left empty stay. It runs when
the task force updates (`0x49bb90`), when it loses a ship that carried
troops (`0x4998c0`), and before a task force is deleted (`0x499fc0`),
which then hands every unit left aboard back to the empire's pool (slot
231, no regroup wait) and deletes the forces. Shipped designs: only the
Troop Ship carries troops (4). A space battle is not among those moments: its
results only mark the ships dead ("Troops of ships the battle destroyed"
below). Ported as `Design::troop_capacity`,
`Fleets::troop_capacity` and `Fleets::cap_troops` (as the sectors clear their
lists, `GameState::clear_lost_task_forces`);
`LoadTroops` refuses units past the room instead of loading them to be
deleted.

## Recruiting (pass 42)

Ground units are built in a colony's build queues like ships (order 61,
planet case `0x3d`, `0x666d00`), as entries whose id is the unit's
technology id (`0x58d7d0` turns `Infantry`, `SpcMarin`, `Mobile`,
`Armor`, `Battloid`, `Psyops`, `Commando`, `Hackers`, `ComCntr` and
`Magazine` into types 0 to 10, ` Militia` into 5, anything else into 11).
Since pass 98 the port puts them in the military queue with the ships
(colony `+0x18`), which category 1 pays for, as the original does.

**Cost** (`0x664a70`, any type but 1 and 2). The technology (looked up in
the empire's map, `0x55d690`) gives `Cost` and `MinTurn` from its own
values (the last of each; no `MinTurn` means 1 turn). The cost is at
least 0; an item whose technology carries a `  Planet` tag is also
multiplied by the square root of the planet's size (no unit has one);
then the owner's `mBuildAU` additions are added and its multipliers and
the third factor applied, each step at least 0, truncated, or the
`Cost` rounded when that gives 0, as for ships. Ground units, like
ships, take batches of 1 to 10 (`0x665200`: the count when the item is
a ship or `0x58d7d0` knows the id), costing the count times the cost,
less the count in percent (`0x665140`).

**Paying** (`0x69b930`, `0x69b9c0`). The money of the queues that have
items buys build points together; the points are then shared by money:
each queue's share truncated, then of what is left the queue with the
second least money gets one if two or more are left, the one with the
least gets one, and the rest go one at a time to the queue whose exact
share is furthest above what it got. Ported as `spending::share_points`.

**Finished units** (`0x665470` default case, `0x667110`). A finished
entry whose type is a unit makes `count` units (1 when 0 or over 10):
`0x59e3b0` with experience 0, the type, the place the planet's slot
`0x2a8` names (`+0x34`/`+0x38`) and that place's `GndCombt`; each gets
the next number from the empire's counter (slot 256, `+0x2e4`) and goes
into the empire's pool (slot 231). (Pass 177: what slot `0x2a8` names
is the planet's main people, not a place.) An id that is not a unit goes to the
AI planet's handlers instead (a build that failed is retried there).

Ported: `RecruitTroops` (the issuer's planet; the empire must know the
type; 1 to 10 units), `ground::recruit_order`, `ground::recruits` and the
pool. Recruits are of the planet's main people since pass 177. The AI
recruits too: its build step draws troops among its items and orders
them with `RecruitTroops` (`ai::ships`, `building::next_item`; see
[`ai.md`](ai.md), "Ordering ships and troops").

## Whose units they are, and how they learn (pass 177)

**A unit's people.** The two bytes `0x59e3b0` is given are a species and a
race. The species (`+0x34`) is the unit's `SpeciesModifier` row. For the
`RaceTrait` row (`+0x40`), `0x6cacb0` finds the people's race record
(`0x6cbe30`) and returns its first `GndCombt` modifier: negated for `-`,
inverted for `/`, as it is for any other operator, 0 without one.

* Militia (`0x596a40`) are of the people of the region that raises them
  (region slot 21). A region with no people raises none.
* Recruits (`0x667110`) are of the planet's main people (planet slot 170,
  `0x6958a0`: the most numerous), or of nobody (`0xff`, `0xff`) when the
  planet is empty.

An empire's picks are added after its race's own modifiers (`0x6c9410`),
and every race has a `GndCombt` of its own. So the picks that add to
`GndCombt` are never found, and nothing else reads the tag (original bug
56). Version 1.3 adds them (plan row 10.15, [ground-picks-1.3.md](../plans/ground-picks-1.3.md)).

Every race's `GndCombt` is 3 or more, so units had been fighting with the
table's lowest row in the port.

**Learning** (`0x59e4b0`, called by `0x59e560`). A unit gains experience
points at the end of each turn, and its level follows from them (0, 10,
30, 60, 100 and 150):

| Where it spent the turn | Recruit (0) | Regular (1) | Higher |
|---|---|---|---|
| In the empire's pool (empire slot 44, `0x6736f0`) | 5 | 1 | 0 |
| In a force (sector slot 44, `0x6c2fc0`, over `0x59db60`) | 3 | 3 | 0 |
| In a force that fought (`+0x44`, set after a battle by `0x59ddd0`) | 9 | 9 | 9 |

Units are paid for and made before the empires' turns, so a new one learns
at once: every new unit in the original's saves has 5 points. (From PR 549 to
2026-12-24 the port trained them twice, so no recruits were ever seen
waiting; `original.rs` checks new units in every pair of saves now.)

**Healing.** `0x59e560` also takes a turn off the wait and clears the
unit's wounds. It would heal one wound only for a force on a planet whose
colony has a mark at `+0x200` (planet slot 313, `0x6a56d0`). The mark's
setter (slot 312, `0x6a56a0`) has no callers, so every wound heals at the
turn's end. Wounds matter only between a turn's bombardment and its ground
battle.

**Checked** against the autosaves: one empire has a unit waiting in its
pool. Its species, its `GndCombt` and its points (one more each turn) all
fit.

**Ported:** `ground::people_rows` and `race_trait`, `militia` (each
region's people), `recruits`, `Trooper::train` and `train_force`
(`GroundForce::fought`), and `original::troop_pool`, which brings waiting
units in from saves, and `original::ground_forces`, which brings in
the forces in saves (below). The unit a
building project can make (`0x651f90`, `GrndInfo`) and the labour robot
(`0x651c10`) never come up in the shipped game (economy-turn.md, "Ordering a
building").

## Ordering a bombardment (pass 43)

Two places call planet slot 316 (`0x6a5880`) with a strength:

* the player's order (`0x43e2e0`, from the combat screen): with the
  destroy flag the strength is 0 and the planet is destroyed; otherwise
  the strength is `level x power >> 2` (unsigned), where the power is the
  `tQuery_BombardmentStrength` total (`0x525c70`) truncated and `level`
  the chosen level; with graphics on it also plays the bombardment
  animation, sized by the strength;
* the AI (`0x637720`, called from `0x637080`): `power x level / 4` with
  level 1, repeated up to four times while its test of the planet's
  defences (`0x637560`) says to go on, or level 4 at once when the planet
  is undefended or the battle is ceded. It never bombards its own
  planet. Only the New Orions' branch asks whether they are at war
  (`diplomacy.md`, "Attacks and relations").

**Power** (`0x525c70`). A query object (`0x5a7a80`, kind 7 at `+4`, its
total at `+0x60` from 0) visits every ship of each of the side's task
forces (combat object kind `+0x1a` 1) that was not destroyed in the battle (`+0x1e`
0; one that got away, `+0x20`, counts too), once per ship in a stack (`+0x20`), and every combat item of the
ship answers it (slot 5):

* a weapon (`tSC_Weapon`, one per mount, built in `0x520260` from the
  design item) adds its `+0x20`, the item's `+0x70`: its near damage;
* a missile rack (`tSC_MissileRack`, one per rack item) with missiles
  left (`+8` above 0) adds its `+0x60`, the warhead's near damage (item
  `+0x118`);
* shields, armor, the hull and fighter bays add nothing.

**At most ten task forces.** The phase (`0x475bd0`) hands the winner's side of the battle record
(`+0x74` or `+0xc4`) to all of this: the power, the troops aboard (`0x637660`), the landing
(`0x637770`), the planet destroyer (`0x6377e0`) and the New Orions' branch. That list was
filled as the battle was found, with ten task forces a side at most (`0x9055d0`;
combat-and-columns.md, "Who fights"), so fleets beyond them sit the bombardment out too, however many are
at the star. In the port `Scheduled::forces`; until network protocol 141 every task force there
took part (`PastRules::idle_fleets_bombard`, [plan](../plans/big-fleet-bombardment.md)).

**System ships count.** Each empire's in the battle (up to 18) are a task force of
kind 1 too (`0x46bd90`, `0x525970`: `+0x1a` 1, and `+0x1d` 1, so they cannot retreat), and
their guns and racks answer with the rest. An empire that shares a system with an enemy can so
bomb it every turn without a fleet: Urna I, turns 221 to 227 of the saves played on from
`qaB70_empty_planet_t221.gam`. In the port `ground::system_ships_power` over `Fleets::defended`;
until network protocol 108 they held fire (`PastRules::system_ships_hold_fire`,
[plan](../plans/system-ships-bombard.md)). Orbital ships are another kind and add nothing.

Ported as `Design::bombard`, less the racks a ship fired empty in the
battle before (`Fleets::emptied`, since protocol 94), and `ground::bombard_strength`. The order is
`Bombard` (a task force of the issuer's at the planet, level 1 to 4, not
its own planet), kept on `Ground::bombardments` and carried out in the
turn's bombardment step (`ground::bombard_planets`, after space combat,
when the task force is still there and not travelling): each region
takes `strength / regions` (its people, against what the region holds
for the owner's race, `population::region_limits`), then the troops the
full strength. Since pass 95 each region's share also hits its buildings
and areas (`planet_buildings::collateral`). The reports, the AI's choice
to bombard and the destroy flag (below) came later.

## The bombardment phase (plan 8.2, 2026-12-23)

After the space battles the original's scheduler has a second phase
(`0x484dd0`; the ground one is `0x486a30`), in which a won assault attacks
its planet from orbit.

**Which planets (`0x4758f0`).** A battle flags its planet when the winning
side went in on Assault Planet against it, and it goes to that side's lead
person. An empire gets at most one planet a turn at a star, and none at a
star where it lost or drew a battle or had one called off (`0x475ec0` asks
only who did not win; original bug 108). With no planet for the player the
phase is skipped.

Read again 2026-12-30, after QA met it with a third empire's fleet in the system:

* `0x4758f0` first goes over every battle of the turn and notes, by star, the empires of each side that is not the
  winner (`+0x30`: 0 nobody, 1 or 2 a side). A battle called off (`+0x182`) keeps 0, so it notes both sides. Then
  `0x475f10` passes over a won planet when any empire of the winning side is noted at its star.
* The original's own saves show it. In 210 of them (a few are copies or replays of one turn) the player's SitRep tells of a won attack on a planet
  (`SBAttackWon`, `TheirPlanetDefenseless`), and in 203 the planet was bombarded. In none of those 203 was another
  battle at the star lost, drawn or called off. In four of the other seven one was: lost at Telum on turns 70 and 85, called
  off at Pinell on turns 202 and 204.
* Winning at once (`0x467680`) asks for ships of the planet's side only, never for the attacker's. A fleet lost in the
  star's first battle therefore still "wins" the second against a planet without bases. The planet stays unharmed: the
  first battle was not won.

Version 1.3 passes over battles called off (plan row 10.9, `bombardment::won`), but lands no troops past the
blockade of a third empire that is not allied with the winner (`bombardment::blockaded`): [called-off-battles-1.3.md](../plans/called-off-battles-1.3.md).

**AI Control (`0x637080`)** is the computer's own step for one planet:
bombard, destroy or land, as [`ai.md`](ai.md) "Landing troops and bombarding"
has it. It is what a row starts on, and what CEDE ALL (`0x486980`) does for
every row, those already committed too (original bug 106; not in version 1.3).

**Control Combat** gives five orders (`0x43ec70`):

* DESTROY PLANET, once, when a task force of the player's can;
* BOMBARD, at most 4 times: every task force of the player's side bombards;
* UNLOAD, once: a bombardment at the highest level, after which neither can
  be used;
* LAND TROOPS, at most 4 times: each lands a quarter of the task forces with
  troops there were at first, and one more;
* LAND ALL TROOPS, once.

The landings take the allies' carriers with the player's own (original bug
107; in version 1.3 only the player's own). Troops that land fight in the turn's ground combat, not here.

**Troops of ships the battle destroyed.** The battle's results
(`0x468970`) only mark a ship dead (`0x4622b0`). What it carried is taken off when
sector slot 70 clears the lists (`0x49cb30`, `0x49bb90`, `0x49ba50`): in turn
step 8, before the space battles, and in step 14, after the ground battles. In
between, a transport shot down still has its troops aboard.

* The screen asks as it opens (`0x442050`). LAND TROOPS and LAND ALL TROOPS are
  lit when some task force of the side has forces aboard and was not destroyed in
  the battle (`+0x1e`, set by `0x46cde0` when its last ship goes). Greyed, they
  say nothing.
* A press asks no such thing (`0x43ec70`): with one transport task force left,
  those destroyed land too, and count for the quarter.
* AI Control does not ask at all (`0x637660`, `0x637770`, only for a task force not
  yet cleared, `+0x75`): it weighs the troops of destroyed transports and lands
  them. The page's troops figure (`0x479bf0`) has them as well, its ships (`0x4999c0`)
  not (original bug 186). In version 1.3 the troops are lost with their ships as the battle ends.

Seen by reading the code; no save of the original at hand shows it happen. The port
took the troops away right after the battle until protocol 49, left the force empty,
offered the landing for it and fought a ground battle of 0 units.

**In the port** the turn is played whole before the scheduler shows, with AI
Control for every planet (`moo3_sim::bombardment::phase`). A computer
empire's side takes the same step at the planet it won, and only there
(row 9.60).
`TurnReport::attacks` has each planet's figures before and after each act.
What the player does is the order `OrbitalAttack { star, orbit, act }`, and
the turn is played again with those given so far, as with the battle orders;
a network game sends them the way it sends battle orders. Each planet has a
random stream of its own, so attacking one does not change another. The
owner and the attacker hear of the first bombardment of the turn only.

**The New Orions** have a branch of their own (their punishment, [`ai.md`](ai.md), "The arrival"), in the port
too since network protocol 112 (`Place::strike`).

**Not as the original yet:**

* the port's landing and bombardment from the star system screen, ordered before
  the turn, stay.

**Task forces that got away take part.** None of it asks whether one retreated from the
battle its side won: not the power (`0x525c70`), nor the page's ships and troops
(`0x479bf0`), nor the landing (`0x637660`, `0x637770`). They only leave when the next
turn moves them. QA saw it at Pinell IV on 2026-12-28 (saves `AFTER_item2` and
`AFTER_item3` of turn 203): with 18 of 57 ships away, and with all 57, the page lists 57 ships
and the transports land. The port left them out until network protocol 85
(`PastRules::retreats_take_all`).

## The ground combat phase (plan 9.61)

After the bombardment phase the scheduler lists the turn's ground battles
the player is in (`0x486a30`), one row each (`grdEntry`, filled by
`0x487020`): the planet, AI Control or Control Combat, and for both sides the
empire, its number of units and its army strength. The player's side is on the left,
whichever it is. An empire no person leads (player state above 2) is left to
the computer from the start.

A battle's entry is `0x74` bytes (`0x59c270`, `0x59c6c0`):

| At | What |
|---|---|
| `+0x10`, `+0x11` | the defender, the attacker gave orders |
| `+0x18`, `+0x19` | their participation modes |
| `+0x1c`, `+0x20` | the attacker's strength and units before the battle |
| `+0x3c`, `+0x40` | the defender's |
| `+0x5c`, `+0x60` | the attacker's strength and units after it |
| `+0x64`, `+0x68` | the defender's |
| `+0x6c` | the result: 2 conquered, 1, 0, -1, -2 repulsed |

The strengths are weighed on a Surface battleground of Plain terrain
(`0x596480`), wherever the battle is fought: the units' strengths added up
(`0x595460`). MILITARY INFO's "Total Army Strength" is another figure, the number
of the owner's units on the planet (planet slot 232, `0x6a1770`). Once a battle is over the row's numbers
read "after / before", and its badge VICTORY, DEFEAT, GAINED GROUND, STALEMATE
or LOST GROUND (`SCHVICTR`, `SCHDFEAT`, `SCHGRD0` to `2`), from the player's side.

COMMIT on Control Combat opens GROUND COMBAT: PHASE 2 (`0x442d60`). READY
(`0x441970`) takes the plan and the weapons and stops the music; its sounds are in
"The planet under fire" below. After the battle the window loses its other tab, its
list is headed `GRCBTLIF` "BATTLE INFORMATION:" and READY says `CMNDONE` "DONE". The
picked unit's details are emptied (`0x441970`).

The list (`0x43ff70`) then has, one under another:

1. `GroundCombat_Phase2BattleReport_First`, 90 high: the theater (`GRCREGTH` with the
   region counted from 0, `+0x270`), the terrain's column (`+0x3c`) and the
   battleground's (`+0x40`; 0 says "Zero-G"), and who went first (`+0x268`,
   `GRCINIAT` or `GRCINIDF`);
2. each line of the radio report as it is heard, in
   `GroundCombat_Phase2BattleInfo_Template`, a row 10 higher than its words ask for;
3. when the report is over, the ten lines of the side's own account, which `0x5978a0`
   writes in English from the program (`+0x29c` the attacker's, `+0x2a8` the
   defender's, `0x59acc0`): units before and after, both plans with "result: Succeeded"
   (`0x599980`, `0x599a40`: another word only for plan 0 or 23, which no battle has),
   the special weapons, the battleground, the shots and hits both ways, and what is
   left of each type on both sides.

A game of version 1.3 counts the region from 1 (original bug 191) and always says
"Special weapons:" (190).

It goes to its end with each of them. **The shots count for the side that fires**
(`0x59ee20` raises `+0x3c` of the shooter's side, the other counts of the target's),
so "Shots fired" is right.

The unit types are the battle's own list (`+0x2b4`, the end of `0x596a40`): the six
fighting ones by `GCUTInfn` to `GCUTMili` of `wsGroundCombat.txt`, then "Support"
(`GCUTSupp`), into which `0x5954a0` and `0x595580` count every later type.

**The table and the map move with the report.** While it plays, a type's count
(`0x595670`) and strength (`0x5957a0`) are `(after - before) * t + before`, cut to a whole
number, with `t` the time played over the whole report's length, 0 to 1. The map's share
moves the same way. Before the battle `t` is 0, after it 1. "Turns contested" has its own
place (`TrnsCntT`, `0x599ef0`), and nothing is ever written after "Notes:" (`MessgesT`).

### How the last two phases go on (2026-12-28)

* **A finished row** has its radio buttons disabled (`ParModeB` slot `+0x50`) and COMMIT hidden, in both phases
  (`0x485370`, `0x487020`). CEDE ALL is disabled (`+0x8c`) once every planet or battle is done (`0x486100` after a
  COMMIT, `0x484dd0` and `0x486a30` as the page is built).
* **The page built anew.** DONE on ORBITAL ATTACK (`0x43fa20`) opens the bombardment page again (`0x484dd0`), and
  each ground battle fought does the ground page (`0x4b63c0` → `0x486a30`). Neither puts back what was picked, so
  every row shows AI Control. COMMIT on a planet goes by the button (`0x486450`), on a ground battle by the choice kept
  in its entry (`0x59b990`; original bug 206).
* **What ends a phase (`0x4b63c0`, every tick).** Space and bombardment need all battles over and the waiting panel up
  (`0x9ebc87`), so NEXT PHASE or CEDE ALL. The ground phase asks only `0x59c8d0`: every battle of the turn fought
  (battle `+0x302`) and, where the player's window was open (`+0x300`), closed after its report (`+0x301`;
  `0x5992a0`). So it ends by itself, at COMMIT on AI Control or at DONE, with no panel: NEXT PHASE there only
  ever asks `CEDEALL`, and `SCHWAIT2` shows only to a player with no ground battle while others fight.
* **The plan a battle opens on** is the draw of `0x595080` ("Setting a battle up"): even odds for 15 plans. Its stream comes
  from the seed table at the planet's number, so a save gives the same one each time, and another than the port's.
  QA's Limited Resistance on the surface and Trap underground are two draws: `A_TR` has `BG` 1, the attacker's own
  battleground, `A_LR` 0.
  The window does not open on it, though: see "The defender's window" below (original bug 218).

The port: `Hud::ground_phase_goes_on`. In a network game a player whose battles are all over is done with the phase and
gets the panel; in the original the page stays while battles between others go on.

NEXT PHASE asks `CEDEALL`. CEDE ALL ends it with the bombardment phase's `SCHWAIT1` (original
bug 134; `SCHWAIT2` in a game of version 1.3), and is greyed once every battle is over.

**With two people in it** a battle runs only when both have given their orders.
COMMIT on AI Control and READY both send the side's plan and weapons
(`0x595a50`, a `tGroundCombatEvent`); its handler (`0x59c6c0`) takes the first of
each side and ignores any later, and fights once `+0x10` and `+0x11` are both set. CEDE
ALL sends them for every battle the player has not (`0x59be60`), and a computer's
side has given them from the start (`0x59c5e0`). COMMIT also turns the player's name
green on everyone's page (`0x4688d0`, `0x487ea0`). Until the battle is fought its row
stays as it was, with no result (`0x487020`), and READY has already become DONE, so the
player can go back to the page and wait there.

**In the port** a network game keeps to that with `BattleStep::CommitGround`: the host
takes no orders from someone who has committed, and tells everyone
(`BattleNews::GroundOver`) once every person in the battle has, or is done with the
phase, or has left. Before protocol 52 the turn's first outcome, with the computer's
plans on both sides, showed at once. Unlike the original, a row the player has
committed to does nothing when COMMIT is pressed again; there the settings open again
and their READY is ignored.

**In the port** (`moo3_client::invasion`) the turn is played before the page
shows, with the plans the computer draws, so in a game alone a row on AI Control is
over at COMMIT. READY's orders (`GroundPlan`, `GroundWeapons`) play the turn again.
The window lists seven types of unit in one order for both sides (`0x441480`), the
militia sixth, at the foot of the list. `Window::information` is the list after the battle.
`GroundRecord` keeps what the page and the window show: the forces and the
regions' holders before the battle, both sides' numbers before and after, and which
side gave orders. The orders were asked for before the turn until now; the original
has no such window, so that is gone.

## The planet under fire (plan 9.16)

ORBITAL ATTACK (`0x442050`) and GROUND COMBAT: PHASE 2 (`0x442d60`) both have
the planet in `PlntDspR`, 181 pixels across (node `0x4f4960`, drawn by
`0x4f53b0`, ticked by `0x4f4eb0`). Its surface turns by a pixel of the map every tenth of a second,
without clouds, and is never darker than 10 of 32. Over it lies a layer as big as
the map, which turns with it and takes no shade; a pixel of it is as solid as
the stronger of its red and blue.
The shading (`0x4f4350` with the columns of `0x4f3930`) is a dark band at the right alone.

**Explosions (`0x4f3420`, 12 ticks a second).** An attack sets how many a second
and for how long:

| Attack | A second | Seconds |
|---|---|---|
| BOMBARD, UNLOAD (`0x43e2e0`) | sqrt(strength) x 0.5 + 1; one more above level 2 | 2; 3 above level 2 |
| DESTROY PLANET (`0x4f4e80`) | 50 | 4 |
| READY in PHASE 2 (`0x441dfc`) | 3 | 20 |

The pictures go by the number a second: up to 3 `SmallBombA`; 4 to 7 a fifth
`LargeBombA`; 8 and 9 two fifths, of which 30% `Nuke`; from 10 on half, of
which half `Nuke`. Each lands on the side that shows, in two tries, and moves a frame a
tick (`0x4f2eb0`): its pixels that are not black replace the layer's. Nothing
wipes the layer, so a faint scorch of the last frames stays. A planet being
destroyed reddens for three seconds, then turns into `PIANSSFire3` as the red
fades in the last. The mercator map beside it shows nothing of this.

**The numbers (`0x43e400`)** fall once a second by a third of what the attack
takes, bars and percentages with them, and the losses reach the report only
when all three have arrived. The rest of the screen does not wait. On their way the
ground forces and buildings are cut to whole numbers (`0x43e6cc`), and the people have two
decimals. The percentages are whole and rounded, in the bars (`%.0f%%`) and in the report,
whose `%buildings:0.0%` puts its `0.0` into C's `%0.0f` (`0x737d20`): it is a width and a
precision of 0, not a pattern with one decimal.

**Sounds** (`EnglishSound.mob`, `EnglishSound/GroundCombat/`). A press on ORBITAL
ATTACK stops the music and fades the last sound over a second.

| Order | Sound |
|---|---|
| BOMBARD | `Bombardment_SM` |
| UNLOAD | `Bombardment-LG` |
| LAND TROOPS, LAND ALL TROOPS | `dropTroops` |
| DESTROY PLANET | `destroyPlanet` at three quarters, `sbe_PhaseBeam` over and over under it |
| READY, no special weapon | `CombatAll` or `CombatLaser`, over and over |
| READY, special weapons | one of `CombatNuclear`, `CombatChemical`, `CombatBio` that is allowed, and one of the two plain ones at half volume |

A battle's sounds fade over half a second when its report is done (`0x43ff70`); DONE on
ORBITAL ATTACK fades them over a second (`0x43fa20`).

**In the port:** `siege_globe.rs` (the planet), `orbital::Count` (the numbers),
`Mixer::play_scene` (the sounds). The turn is played again before the explosions
start, so on a slow turn they come a little after the press.

## Destroying a planet (pass 187)

**Who can** (`0x49f3d0`, for each ship of the task force still there,
`0x49ac10`): a ship whose design has a weapon with a `PntDstWp` value in
its technology, on a mount whose technology is in a list the game fills
as it reads the technologies (`[0x9d9148] + 0x40`, at `+0x11c`): those
with a `PntDstMt` value (`0x5579a1`). With the shipped sheets that is the
Stellar Converter on a heavy or spinal mount. The AI's designer does not
know about the mount: on the smaller hulls it arms a planet destroyer
with the weapon on a standard mount, and that ship destroys nothing.

**Who does.** A person from the combat screen (`0x43e2e0`), or a computer
empire in place of its full bombardment ([`ai.md`](ai.md), "Landing
troops and bombarding"): its first task force with such a ship.

**What happens** (`0x6a27a0`), after the `TheyDestroyed` and
`WeDestroyed` reports:

1. `0x5bed30` picks the `MoralOutrage` row and its chance in a hundred:
   `DestroyPopulated` when an empire owns the planet, its people plus 8 a
   region (all halved, the row's figures too, when that empire is the destroyer itself); `DestroyLightlyPopulated` when only others live there, 8 a
   region; `DestroyUnpopulated` otherwise, 5 a region. When it passes (no
   roll at 100 or more, else `[1, 101)`), every empire in contact with the
   destroyer takes the row (`0x5befa0`, [`diplomacy.md`](diplomacy.md)).
   The sheet's own `ChancePop` and `ChanceReg` columns, in a second table
   of the same name, are not read; the numbers are in the code.
2. The owner loses the planet (`0x6a2c40`): its capital and so perhaps
   the empire, its queues, one planet and the planet's value as a war
   loss. Every force there but the destroyer's breaks up into its
   empire's pool, as on any planet that leaves its owner
   ([breakaway.md](breakaway.md), "The forces there").
3. What is left is counted as a loss and removed: the colony's buildings,
   the destroyer's own forces, and in each region (slot 73, `0x6c1810`)
   the buildings, areas, people and specials. The region belongs to
   nobody and its ecosystem is -10, none.
4. The planet is marked: `+0x78` is -1, its value 0, its climate index 120
   and atmosphere 0 (120 and 10 as terraformed), and its climate class 7
   for every species. With the mark it holds nobody (`0x698f60`) and is
   worth nothing (`0x6a79e0`). Its moons and its own specials stay.

Of the 11,216 planets and moons in the 8 saves at hand, none has the mark.

Ported as `destroy.rs` (`can_destroy`, `GameState::destroy_planet`), the
`DestroyPlanet` order, carried out in the bombardment step, and
`Body::destroyed`, which saved games load. In the client both attacks are
clicks on the star system screen ([`ui-layouts.md`](ui-layouts.md), "System panel
buttons").

## The defender's window (8.2, 2026-12-29)

Read in the code and seen in the original: in a private copy the player's number (`*0x9d8d94 + 2`) was set to the
defender's before COMMIT, on QA's KLACKON save of turn 202 at Pinell IV.

* **Headings.** ATTACKER and DOMINANT ARMY RACE are the attacker's whoever looks (`0x442d60` fills `AttackrT` and `DomRaceT`
  from battle `+0x54`), and so are ATTACKING and DEFENDING under the map. A defender reads "ATTACKER: KLACKON" over a list of
  "Defender ..." plans. Nothing on the page names the defender's own army.
* **Sides.** OUR FORCES, OURS and "Ours" of the preferences are the viewer's side, by `0x599c40` (is the player at the PC the
  attacker). All boxes are open to a defender, and READY writes to their side (`0x441970`).
* **The plan box opens two lines below the plan drawn** (`0x442d60`; original bug 218), for both sides. `0x599550` counts the
  side's allowed plans from Surrender to the drawn one, that one included, and the count is used as a place counted from 0 in a list
  without Surrender (`0x5997a0`). Setting it calls the list's own handler (`0x440690`), so the plan is ordered
  (`+0x250`, `+0x254`) and lights its intensity if it fixes one. Read from memory: drawn 10 became 12 for the attacker (Limited
  Resistance, Low lit), drawn 35 became 37 for the defender (Surprise, High lit). AI Control keeps the plan drawn.
* **DETAILS.** A unit is its number and type, "434 Mobile" (`0x59e5c0`); the number is the empire's own count of units built
  (`+0x400` of the empire), which the port does not keep: it counts the side's units there. Forces are "58 Mobile Army". Militia are a
  force called "Unknown" (`0x59d4d0` with no name), numbered from 1 over all regions (`0x596a40`).
  The list is a tree of `GroundCombat_Phase2Details_Template` lines, 15 high, black: the heading over it, then OURS, THEIRS, forces and
  units, each depth 6 further in (8, 14, 20), a branch's first line right under its heading and the others one pixel lower. Only a
  heading's arrow folds it (`0x440e70`), its words do nothing. A picked unit has a light ground. The wheel over the list scrolls it.
* **OVERVIEW** falls from before to after as the report plays, each figure cut to a whole number (`0x595670`, `0x5957a0`):
  beaten militia of 10 worth 80 pass "0/7" shortly before the end and end at "0/0".
* **The scheduler's row** has the player's empire on the left under FRIENDLY PLAYERS and the attacker on the right.
* From the code alone: the radio report (`0x599f00`), the account's ten lines (`0x5978a0`), the result (turned round for a
  defender) and the SitRep's `GSSRDef` lines are as the port had them.

The port: `ground_window::Window::open`, `rows` and `units_drawn`. In a game of version 1.3 the plan box opens on the plan drawn, and
lights the intensity it fixes, or Low (plan row 10.14).

## The radio report (pass 207)

The game's voices (`EnglishSound.mob`, 221 files under `GroundCombat/`)
are a ground battle's radio report. The ground battle screen's state
(`tGameStateTestGroundCombat_v5`, `0x4e92e0`) fights the battle, then
builds the report once (`0x599f00`) for the local player, the
listener, and plays it until it is over (`0x59ac70`).

`RadioShowTags.txt` has eight tables of line tags (read by `0x58f410`
into `0x9eb954` and the rest). A tag names its line of text
(`wsRadioShow.txt`) and its voice (`GroundCombat/<tag>.AIF`). A cell
outside a table gives `ErrorVal` (`0x58f3b0`). Every roll uses the
battle's stream (`+0x18`) after the battle, half-open as always. In
order, the report is:

1. `TextIntro`: row `[0, 6)`, the attacker's column or the defender's.
2. `TextByListenerBattlePlan`: the listener's plan's row (attacker plan
   minus 2, defender plan minus 25, so `A_MAS` and `D_MAS` are row 0),
   column `[0, 2)`, plus 2 when the listener attacked and the battle
   moved no ground (listener result `+0xa0` or `+0x190` of 0).
   Nothing else is asked: not who won, nor how many shots hit
   (`0x59a00e` to `0x59a03a`). So "We pounded them relentlessly, sir."
   (`RSTECW02`, row 6, the second winning line) is heard by an attacker
   with Echelon that lost ground or was thrown off without a hit, and by
   a defender with the seventh plan of its list whatever came of the
   battle (QA, 2027-01-01; the port does the same).
3. `TextByOpponentBattlePlan`: the opponent's plan's row, column 0 in
   that same case, else 1.
4. Up to two `TextByEvents` lines. Twelve flags are set, each for the
   listener (rows 0 to 5) or the opponent (6 to 11), from the side's
   record:
   * Cannot Hit: misses at the side (`+0x94`, `+0x184`) above 0.95 of
     the shots it fired itself (`+0x90`, `+0x180`; original bug 192);
   * Cannot Damage: hits stopped by armor (`+0x98`, `+0x188`) above
     0.95 of those shots less the misses at it;
   * Grossly Outnumbered: attacker strength (`+0xc8`) under three times
     the defender's (`+0x1b8`) for the attacker's side, and three times
     the attacker's above the defender's for the defender's;
   * Outnumbered: the same with 2, checked only when the listener's
     grossly outnumbered flag and the opponent's outnumbered flag are
     clear;
   * Hostile Environment: the planet's rating for the side's species
     (`+0x48` slot `0x5c`) minus 2 is 4 or more, and the other side's
     under 4;
   * Battle Ground Advantage: the side's species' `RaceModifiers0` cell
     for the battlefield's terrain (`+0x3c`, `0x58e5a0` into
     `0x9c2a20`) is 0 or 1, read unsigned, and the other side's is more.

   A roll of `[0, 6)` above 2 chooses which kind of filler comes first.
   Then, while flags are counted and fewer than two lines are picked, a
   roll of `[0, count)` walks the fourteen flag slots to a set one; its
   column is `[0, 3)` for the listener's or `[3, 6)` for the opponent's.
   The count goes down but the flag stays set, so the same event can be
   told twice.
5. Filler up to two lines, in turn: `TextByUnitType` row 0 (always
   infantry), column `[0, 3)`, plus 3 in the stalemate case above; or
   `TextBySpecies` at the defender's species (`+0x144` side), column
   `[0, 2)`, plus 2 in that case.
6. `TextWinLoseDraw`: row `[0, 6)`, column 0, or 2 when the listener's
   result is 0.
7. `TextByResults`: row 4 when the attacker took the planet (result
   99), row 3 when it was thrown off (-99), each with column `[0, 3)`
   plus 3 for the defender; else row 0 (ground gained) with column
   `[0, 3)` when the listener's result is not 0, or row 1 (stalemate)
   with column `[0, 6)`.

On a conquest `0x599f00` also calls `0x595cd0` (pass 208), which may
hand the attacker one of the defender's technologies, drawing on from
the battle's stream after the report's last roll:

1. The planet's value is worked out again (planet slot `0x458`,
   `0x6a79e0`) and read (slot `0x45c`, `+0x168`). A roll of `[0, 1000)`
   above it captures nothing, so a planet worth 330 gives a third of a
   chance.
2. Both empires' known technologies are listed (`0x55be80` state 3 with
   an allowance of 5), and the attacker's are taken from the
   defender's. Nothing left, nothing taken.
3. One is drawn from a squared list (`"0.2"` and `"0"`, `0x420760`),
   each with weight 1: an even draw.
4. The attacker's project for it is opened if it has none (`0x55d3c0`
   state 2) and finished at once (`0x55fdf0`). An Antaran technology
   (`AntarX01` to `AntarX05`) also makes the attacker one of its
   artifact's holders (`0x464ba0`).
5. The local player, when it is the attacker, is told `GCTechCaptured`
   ("Your ground forces have captured a technology: %Value1%!") with
   the technology.

As `0x599f00` runs only in the ground battle screen, a capture can only
happen in a battle a person fought; battles between computer empires
never give one.

Each line's words are its tag's string, or the tag itself; the voice
is found by name, and one that is missing plays `dummy.aiff`. The
lines follow one another, each as long as its voice (`0x914358` times
its length in seconds), or a second without one or with sound off.

The shipped tables leave `TextIntro`, `TextWinLoseDraw`, `TextBySpecies`
and `TextByOpponentBattlePlan` all `BLANK`, a silent line with no
words. Of the 348 tags the other tables name, six `RSUBAR` (battleoid)
tags have no words, and `ESUARMW3` and `RSEDWO01` to `RSEDWO03` (an
attacker thrown off the planet) have no voice. The defender's plan rows
are one off from row 1 on, as there is no `D_VE`, and so are the
attacker's last three (`A_RET`, `A_FW`, `A_AM`), as there is no `A_FOR`.

By their words the listener's columns of `TextByEvents` say "we": we
cannot hit, our weapons do nothing, we are outnumbered, we suffer here,
the ground favors us; the opponent's say the same of the enemy. So Cannot
Hit and Cannot Damage are also set for the wrong side: what missed the
attacker was fired by the defender.

### The report in a game of version 1.3 (plan row 10.23)

`radio::report_v13` ([plan](../plans/ground-reports-1.3.md)) has the same
parts in the same order, from its own copy of the stream:

* **Lost** is a negative result, or none for an attacker. The plan's line,
  the unit line and the species line then come from the losing columns.
* Plans are found by the row's name. Massed Force and Surrender have none
  and give no line.
* Outnumbered goes by the strengths before the battle (`before`), 3 times
  or 2 times, for the weaker side only. The sheet's heading says 1.25 to
  2.99 for the milder one; 2 is cthis's choice.
* Cannot Hit and Cannot Damage weigh what missed or bounced off a side
  against the other side's shots, and are said of the side that fired.
* The unit line is of the listener's most numerous type before the battle.
  There is one at most, and blank lines do not fill its place.
* Ground lost takes `TextByResults` row 0, columns 3 to 5.
* Battleoids' words come from `RSUBAT` (`moo3_data::rules::radio::words`).

A captured technology is still drawn after the original's report
(`GameState::capture_technologies`), so it is the same in both versions.

### When the campaign-complete lines play (rechecked 2026-12-22)

`0x599f00` picks the `TextByResults` row by the battle's result, not by
the row headings, which are the wrong way round:

* The attacker took the planet (attacker result `+0xa0` = 99: no
  defending units left after the rally, or the defender's plan is
  Surrender): row 4, headed "Campaign Complete (Defender wins)", whose
  tags (`RSEAW*`, aggressor wins) say the planet fell.
* The attack was thrown off (defender result `+0x190` = 99: no attacking
  units left, or the attacker's plan is Surrender): row 3, headed
  "Campaign Complete (Aggressor wins)", tags `RSEDW*` (defender wins).

The column is `[0, 3)` when the listener (the local player,
`0x599c40`) is the attacker and `[3, 6)` when it is the defender, so
"Listener 1 to 3" are the attacker's three lines and "Opponent 1 to 3"
the defender's, whoever listens. What each side hears:

| Result | Attacker hears (columns 0 to 2) | Defender hears (columns 3 to 5) |
|---|---|---|
| Planet taken (row 4) | `RSEAWO01` to `03`: "This world is ours now!" | `RSEAWL01` to `03`: "The planet is lost to us for now" |
| Attack thrown off (row 3) | `RSEDWO01` to `03`: "We cannot take this planet" (no voice: the files are `RSEDWW01` to `03`) | `RSEDWL01` to `03`: "The enemy is in complete retreat" |

Row 2 (Surrender) is never picked. The report is built only when a
person watches the ground battle, for that person.

### Tags the tables misname

Checked against `EnglishSound.mob` and `wsRadioShow.txt`. The original
plays the tag as written, so each of these is silent or repeated there:

| Table, row, column | Tag in the table | What exists |
|---|---|---|
| `TextByResults`, row 3, columns 0 to 2 | `RSEDWO01` to `03` (words, no voice) | voices `RSEDWW01` to `03` (no words) |
| `TextByUnitType`, Armor, column 2 | `ESUARMW3` (words, no voice) | voice `RSUARMW3` (no words) |
| `TextByUnitType`, Infantry, column 2 | `RSUINFW2` again | `RSUINFW3` (words and voice) |
| `TextByUnitType`, Battleoids | `RSUBARW2` twice, `RSUBARW3`, `RSUBARL1` to `3` (voices, no words) | `RSUBARW1` (words, no voice); the words of the others are under `RSUBATW2`, `W3`, `L1` to `L3` |
| `TextByListenerBattlePlan`, Spread Defense | Fortify's `RSTFRW01`, `02`, `RSTFRL01` twice | `RSTSDW01`, `02`, `RSTSDL01`, `02` (words and voices) |
| `TextByListenerBattlePlan`, Fortify, Lose2 | `RSTFRL01` again | `RSTFRL02` (words, no voice) |
| `TextByListenerBattlePlan`, Harass, Lose2 | `RSTHAL01` again | `RSTHAL02` (words, no voice) |
| `TextByListenerBattlePlan`, Trap, Win2 | `RSTTRW01` again | `RSTTRW02` (words, no voice) |

The port puts right the first three rows and Spread Defense's, whose own
voices shipped (row 9.47, cthis's decision on U-04): the cells as the
tables load (`moo3_data::rules::radio::load`), and the voices filed under
another name when they play (`radio::voice`). The rest stay as written.

The port records each ground battle in the turn's report
(`ground::GroundRecord`, with a copy of the battle's stream once it is
over) and picks the lines with `radio::report`. A battle the player led
in its window (see "The ground combat phase") plays them there once it is
fought (`ground_window::Window::fought`). The lines fill the pre-battle list's
place one by one, each with its voice, and DONE closes the window.
Port choices:

* The original rolls after collateral damage and before the turn goes
  on; the port's copy of the stream is taken at that point, so a
  report draws the same lines however often it is shown, and each
  player's from the same point.
* The voices play at the interface sounds' volume.
* The capture is drawn in the turn (`moo3_sim::radio::capture`, from
  `GameState::capture_technologies` after the ground battles), for any
  battle with a person on either side, after the rolls of the report
  that person hears: the attacker's when it is a person, else the
  defender's. With people on both sides the original's clients would
  each draw from their own report; the port takes the attacker's.
* The planet's value is worked out from the planet as it was before the
  battle, where the original works it out again after collateral damage.
* A new project's rolls use the battle's stream, as a stolen
  technology's use the spy's.
* Lines with no words take no room in the list, and the port breaks
  long lines itself at about 34 letters, as the list's style does not
  wrap.

## Ground forces in saves (7.4, 2026-12-17)

A sector's load (`0x6108c0`) reads two lists: its task forces
(`tFlotilla`, `0x5fd730`, at `+0x74`) and then its ground forces
(`0x605c40`, records of 0x60 bytes made by `0x59d4d0`, at `+0x80`),
each placed again with `0x59dcd0`. A ground force is saved as its
units (`0x606020`, as in the pool), the bytes `+0x1c` to `+0x1f`
(empire slot, the unit type it was built around, level, experience
row), its name ("3 Marine Division"), `+0x38`, where it is (`+0x3c`
and `+0x40`: 0 and a planet reference, star in the second byte and
orbit in the third; or 1 and a task force, whose index in the same
sector is the low byte), whether it fought (`+0x44`) and breaks up
(`+0x45`), and `+0x48` (-1 in every sample).

The early autosaves hold none, but a 100-turn game holds 336 by turn
100, all on planets but one Mobile Corps aboard a transport armada.
Until they were loaded the port's ground upkeep left them out, and the
maintenance item came out 1 AU or more low: with them, loaded upkeep
equals the next save's item 9 for 698 of 733 empire turns of that game
(169 before). The rest are the person's empire, whose orders the probe
does not replay, and one empire's first turn.

## What a port needs first

1. Ground units: unit types and their stats (from the tech tables),
   recruiting from the draft pool, armies on planets and in transports.
2. Troop transport and invasion orders (landing units on an enemy
   planet).
3. The battle object (`0x596a40`) and its resolution (`0x599740`,
   `0x599750`): battle plans, strength and casualty ratios, advance
   after combat.
4. Bombardment, ordered during space combat.
