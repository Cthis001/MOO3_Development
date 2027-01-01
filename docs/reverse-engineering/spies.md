# Intelligence and spies

Plan item 5.5. Each empire has an intelligence office
(`tIntelligenceOffices`, vtable `0x929074`, at empire `+0x26c`) with its
recruits in training and its spies. The spy record's functions are at
`0x6cc4c0` to `0x6ce900`, the tables' at `0x6ced70` to `0x6d28a0`. The port
is in `crates/moo3-sim/src/spies.rs`, its tables in
`crates/moo3-data/src/rules/spies.rs`. The notes are in our own words; no
decompiled code is kept in the repo.

This page is how the original does it, and so a game of the original's. In a game of 1.3 (`GameState::spies_count`, protocol 162) missions,
scandals, the cover-up, the two checks, fingered and operation points and the refund go by the tables instead:
[the plan](../plans/spy-missions-1.3.md) has each difference and what was our own choice.

## Pass 52: recruiting, upkeep, orders and the dice

### Tables

The block at `*(0x9d8d94 + 0x70)` holds them, loaded by position.

* `SpyBuilding.txt` (`0x6d08a0`): `SpyTimeCost` (turns `+4`, AU `+8`: 3
  and 100), `SpyTimeCostbySpecialty1` (what each circle adds, none then
  Military to Scientific, `+0xc` and `+0x28`), `MaxSpiesPerBurner` (`+0x4c`,
  4: recruits training at once), `SpyDefaults` (loyalty `+0x50`, 95;
  `ReserveSpiesPerOppressPt` `+0x54`, 5, where 0 is read as 1),
  `SpyCostByStatus` (upkeep shares from `+0x58`: on the bench 0.04, then
  in the field at risk none, low, average and high, 0.08 to 0.26).
* `SpySkills.txt` (`0x6d1ba0`): `SpySkillAssignmentByCircle` (6 rows by 17
  skills, bytes at `+0x80 + skill × 7 + circle`) and
  `SpySkillAssignmentByMission` (the one `Blunt Instrument` row, bytes at
  `+0xf7 + skill`). `ByRace` is not read here.
* `SpyMissionDieRolls.txt` and `SpyMissionDieMods.txt` (`0x6d0d00`):
  `SpyDieRolls` (12 rows at `+0x13c`: die size, outcome count, the highest
  roll of each outcome; `0x6d26c0` gives the first outcome a roll fits, or
  255 past them all), `SpySavingRolls` (die `+0x114`, then what Old
  School, Charming and Seductive add, `+0x118`), `SpyMissionRollMods`
  (17 skills by 12 rows, `+0x140`), `MiscMissionRollMods` (columns by 12
  rows at `+0x470`, every cell through `atoi`, so 0.5 is 0 and -1.5 is -1),
  `SpyPanicMods` (five fixed values at `+0x478`), `SpyRingRolls`,
  `SpyRingMods`, `CompCivSpyMod` (two rows, Offensive and Defensive, of
  25 columns, at `+0x108`: the leaders' spy skills, read by `0x6d2390`
  and `0x6d23c0`; `SpyRules::leader_mods`) and the press mods.
* `SpyNames.txt` (`0x6d1ac0`): `OperativeNames`; `+0x120` is the count, 1,087. The sheet has
  1,086 names: its `RowHeadingsStart` line carries a comment, and the reader (`0x6f5670`,
  `0x6f5980`) takes the rest of that line for row 0, which has no name ("No Name"). Achilles
  is row 1.

The die rows, in order: insertion, papers, fingered, evasion, captured,
squeezed, imprisoned, escape, mission (`Blunt Instrument`), extraction,
secret police search, scandal attribution.

### A spy (`0x88` bytes, `0x6cc4c0`)

| Offset | What |
|---|---|
| `+0` | slot in the office |
| `+4`, `+8` | owner, target (-1 for none) |
| `+0xc` | experience, 0 to 10 at birth |
| `+0x10` | circle |
| `+0x14`, `+0x18` | dagger and cloak, 1 to 10; read with `SpDagger` and `SpCloak`, clamped 1 to 10 (`0x6cce70`, `0x6ccd10`) |
| `+0x1c` | luck, never below 0 when changed by the dice (`0x6cd080`); read with `SpLuck` (`0x6ccba0`) |
| `+0x20` | loyalty; read with `SpLoyal`, at most 100 (`0x6ccb00`) |
| `+0x24`, `+0x28` | skill count, up to three skills |
| `+0x34` | name text |
| `+0x4c` | name row, from 0, where row 0 is "No Name" |
| `+0x50` | how fingered it is; read with `SpyFingr` (`0x6ccdc0`) |
| `+0x54` | training cost, before `SpyCost` |
| `+0x58` | status: 0 bench, 2 inserted this turn, 3 in the field, 4 in prison |
| `+0x60` | turns in the field |
| `+0x64` | exposed: may panic |
| `+0x65` | runs its mission twice this turn |
| `+0x68`, `+0x70` | what a failed insertion (1, with the target) or extraction (2) left |
| `+0x78`, `+0x80` | standing order: 1 insert (with the target), 2 extract, 3 retire |

### The budget and recruiting

The empire's update after the orders (empire slot 78, `0x6777c0`) takes
each budget item out of the treasury (`0x6200c0` reads item `n` at empire
`+0xb8 + 4n`; intelligence is item 8), then calls office slot 12
(`0x68c900`):

1. The spies' upkeep is taken from the treasury. Each spy's is its cost
   times its status share (bench, or the target's risk level for a spy
   abroad, `0x6d25e0`), times an empire-wide factor at empire `+0x28`
   (the Heavy Foot of Government, [`economy-turn.md`](economy-turn.md)),
   rounded up (`0x6ccc50`).
2. What is left of the budget (budget less upkeep) trains recruits: a
   circle of 1 to 8 (1 to 10 when empire slot 211 gives a tag: the
   research ministry's goal, see [`ai.md`](ai.md), "The research goal"),
   capped at 6; its cost is the training cost times
   `SpyCost` (`0x6cda80`). While it fits, the recruit joins the line if
   there is room (`MaxSpiesPerBurner` plus `SpyTotal`, `0x6ce6c0`) and
   the treasury pays for it; either way what is left goes down by the
   cost. So the treasury pays the budget item and then the upkeep and
   recruits on top of it; the port does the same.
3. The first recruit in line trains a turn (`0x6cdd60`); its time is the
   training time plus `SpyTime`. When done it becomes a spy.

A new spy (`0x6cd6d0`): experience `[0, 11)`, cloak `[1, 11)`, dagger
`[1, 11)`, luck `[21, 31)` plus its training time, loyalty from
`SpyDefaults`. Cloak, then dagger, may move by one (the weighted list with
10, 70 and 20 balls for down, none and up, its "squared" byte cleared,
with no threshold). Then the skills (`0x6cd290`): a draw
of 0, 1 or 2 from the same 10, 70, 20, then that many skills
from balls per skill (`ByMission`, plus the circle's `ByCircle` row,
merged by skill), each drawn skill taken out. Last a name not used by
another spy of the office (`0x6d1e90`: a roll `[0, 1087)`, then the next free row, back to 0
after the last). The text of the sheet's own column is copied to the spy (`+0x34`) and saved
with it, and every screen and SitRep link shows that copy (`0x445b50`). The strings file has
other words for 18 rows ("Collins" for "Corinthian"), which the original never shows. Checked
on the spies of 78 saves.

Orders (office slot 1, `0x689c40`): `0x2a` recruits a circle, paying its
cost first (a full line keeps the money); `0x2b` cancels a recruit,
refunding its cost times the turns it had left over its time
(`0x6cd8c0`); `0x1d` insert into a target, `0x1c` extract, `0x1e` retire.
`9` to `0xd` are the office's settings (pass 143, below).

**The office's settings (pass 143).** Only the screens send them
(tEmpire slots 158, 161 to 163, and `0x5ad010`). The constructor
(`0x689270`) sets the rows' low values (`+0x8` to `+0x10`) to 0 and their
high values (`+0x14` to `+0x1c`) to 1, `+0x50` to 1 and `+0x58`, `+0x5c`
to 0.

| Order | Sets | Read by |
|---|---|---|
| 9 | row `i`'s low (`+0x8 + 4i`) and high (`+0x14 + 4i`) values | office slot 20 (`0x677200`, the high value); the scandals ask it for row 1 (`+0x18`) |
| 10 | `+0x50` (the order's second byte) | slot 25 (a getter) and the dead slot 67 |
| `0xb` | clears item `i` (`+0x20 + 16i`) and takes its price from the treasury (empire slot 276, `+0x9c`) | the items themselves: nothing (see below) |
| `0xc` | operation points `+0x58`, and `+0x5c` their cost (slot 27, AU from the funnel tables) | `0x68e2a0`: each roll adds the owner's points times `MiscMissionRollMods` column 9; `+0x5c` is never read |
| `0xd` | risk `+0x6c + 4i` | worked out again at the start of the next turn (`0x689810`) |

An item's price (office slot 24, `0x68d880`): item 0 is 15 (`0x6891b0`);
item 1 (`0x6890f0`) is 3 plus, for each sector, 2 and each task force's
1 and its ships (`0x49ca90`), times the empire's cost factor (`+0x28`);
item 2 (`0x6891d0`) is the office's spy places (`+0xf0`) plus 2. The
original checks no row, item or empire index. The port refuses one out
of range and counts the empire's task forces for item 1 (one sector
each). `Command::SpySpending`,
`SpyFocus`, `SpyItem`, `SpyOperations`, `SpyRisk`.

### The start of an empire's turn (office slot 11, `0x68c8b0`)

Empire slot 44 calls it before its other work.

* **Edge** (`0x689600`, `+0x110`): the owner's `SpOff` plus its spy
  office leader's skills, less each other empire's `SpDef` plus its
  internal security leader's skills; 0 for itself, the owner's side alone
  for an empty slot. The skills come from `CompCivSpyMod` by the leader's
  type and nature ([`leaders.md`](leaders.md), "The empire's other
  jobs"); a plain leader's add 0 with the shipped table.
* **Risk** (`0x689810`, `+0x6c`), 0 to 3 per empire: 0 unless they have a
  relation that is not enforced peace. Then a sum: the casus belli band
  and the relation band (meant to add -3 to 3 each, but the original
  compares the band numbers, 0 to 16, with relation values such as 170,
  so both always add 0), its border policy towards them (the side's `+0x30`:
  0 → -1, 1 to 3 → +1 to +3), a third of the difference in power at the
  last snapshot (added when it is placed level or better, taken off when
  it is behind), and the edge
  (a negative edge over 5, a positive one over 10, rounded). The sum over
  4, toward zero, clamped. Each empire's whole turn comes before the next
  one's, and contact (`0x67b3b0`) is part of it, so an empire met on a lower
  empire's turn has its risk that same turn; a higher one from the next on. In the
  long game's saves all eight pairs met that way show it. The port weighed
  both a turn later until network protocol 45.
* **Luck** (`0x6cd0e0`) for each spy: inserted becomes in the field; a
  d100 under 85 costs 1 luck; prison costs 1 more; if luck (with
  `SpLuck`) is gone the spy is lost, otherwise turns in the field count
  up (in the field) or reset.

### The five spy phases (turn step 6, office slots 51 to 55)

Every empire runs phase 1, then every empire phase 2, and so on.

1. Spies told to retire leave.
2. For each spy not on the bench: one told to extract rolls extraction;
   on success it is back on the bench with nothing fingered. The order is
   cleared either way. A spy in prison ends the phase for the office.
   An exposed spy checks for panic: `SpyPanicMods` for the target's
   government group times (oppression plus bench spies over the reserve),
   plus fingered (halved unless Paranoid, rounded up), plus the luck
   constant less luck, plus the loyalty constant less loyalty; at least a
   d100 and the spy tries extraction, otherwise the phase ends for the
   office.
3. Spies in the field face the target's secret police.
4. Spies told to insert set their target and roll insertion; success
   means status 2. The order is cleared.
5. Each spy in the field or in prison acts (`0x6cd5f0`): in prison, it is
   exposed and rolls prison, a success putting it back in the field;
   otherwise it rolls its mission, and a success would apply the
   mission's effect (`0x6cc5e0`, not ported; the port keeps the outcome).
   Then each again: a second act if insertion granted it, Disguises
   lowers fingered by one, luck under 1 loses the spy, under 6 exposes it.

So one spy can be caught and killed in one turn, with both lines told (QA's
Coyote, 2026-12-29). The turn step (`0x4d21f0`) calls slots 51 to 55 in order. In
phase 3 the questioning (`0x68c060`) sets status 4 and posts `SpyPrisonSqueeze`
("captured and is being questioned"); in phase 5 the same spy, now in prison,
rolls prison (`0x68b8c0`), can be questioned again and die with
`SpyDeadKilledSqueeze`, whose three texts are `SPY19` ("slain"), `SPY20` and
`SPY21` ("during questioning"). Being caught while inserted (phase 4) does the
same. A report posted is never taken back. The port's phases are the same.

### The dice

A roll is `[1, die]` plus the spy's modifier (`0x68e2a0`), matched to the
row's outcomes. The modifier: each skill's `SpyMissionRollMods`, the edge
over the target (slot 0 without one), cloak and dagger times their
`MiscMissionRollMods` columns (0 and 10), the owner's operation points
(`+0x58`) times column 9, the target's oppression plus its
bench spies over the reserve, rounded, times column 1, 2 or 3 by
government (Unique and Hive; Despotism, Corporate and Unification; the
rest; with no target 2 times column 3), and fingered times column 8.
Insertion and extraction add `SpInsert` less the target's `SpRepel`.

The table holds four fractions, and the game reads whole numbers by taking
every digit and passing over the point (`0x6e70c0`). So Escape's
"Fingered Value Multiplier" of -1.5 counts as -15, and the 0.5 for operation
points in Evasion, Imprisoned and Secret Police Search as 5 (seen in the
running game's memory, `[[0x9d8d94] + 0x70] + 0x470`, by column then row).
Computers give no operation points, so only the first matters to them: a spy
fingered once rolls 15 lower to escape, twice 30 lower. See row 225 of
[original-bugs.md](../original-bugs.md).

Two checks recur: a d150 (`0x68a2b0`) under twice the experience, twice
cloak plus dagger, 10 when the target's risk is 0 (else -5), luck,
loyalty, 10 for Fully Indoctrinated, 5 for Old School, less the target's
pressure (as above), plus the edge; and the saving roll (`0x68a420`), the
`SpySavingRolls` die under luck, half of cloak plus dagger, the skill
bonuses, less the pressure, plus the edge. Both compare without
sign (`0x68a3fd`, `0x68a594`), so a sum below 0 always passes
(`docs/original-bugs.md`).

The outcomes chain into each other; the port's `Dice` follows each table:
insertion (slot 44) and extraction (41) lead to evasion (40), papers (45)
or fingering (42); papers fail into evasion or capture (38); capture leads
to squeezing (47), escape (39) or loss; squeezing ends in prison, loss
(the target's office counts the catch) or nothing; prison (43) wears down
luck and loyalty and may lead to escape; the secret police (46) and the
mission (37) start their own chains. A spy lost partway through a chain
still has its later steps rolled (the original writes to the freed
record); the port rolls them too, so the dice stay in step.

## Pass 135: missions (`0x6cc5e0`)

A spy whose mission roll succeeds (phase 5, `0x6cd5f0`) hands the dice's
two outcomes to `0x6cc5e0`: how open the target is to black and to blue
operations, as columns of `ActivityOpportunityMods` (Normal 1,
Restricted 0.4, Very Restricted 0.7, Nil 0).

**The table** (`SpyMissions.txt`, loaded by `0x6ced70` into the mission
table at `[0x9d8d94]+0x74`): `ActivityOpportunityMods` must have exactly
four columns, then each `BluntInstruments` row (`0x38` bytes): the
mission's tag (`+0`), circle (`+8`; Military 1, Political 2, Economic 3,
Social 4, Diplomatic 5, Science 6), type (`+0xc`; Black 0, Blue 1),
lottery balls (`+0x10`), cover-up rating and scandal factor (`+0x14`,
`+0x18`), dagger usage (`+0x1c`), the reports to the spy's owner and to
the target (`+0x20`, `+0x24`), the event class (`+0x2c`), the turns
(`+0x30`, a byte) and the text the effect reads (`+0x34`).

**The draw** (`0x6cfc70`): every row of the spy's circle goes in a
lottery (the generic weighted list; the `"0.2"` threshold is set and then
cleared, `0x6cfce1` to `0x6cfcf0`, as for talents and skills, so few balls
never leave a row out) with its balls times the black or blue openness, rounded down. A
drawn row of class `NA` (none in the shipped table) is no mission.

**The effect** is a random event's, made by the row's class
(`0x67eac0`; an unknown class does nothing more): it takes the target
(slot 6; for planet modifiers one of the target's planets, a roll), then
reads the row's text (slot 7) as changed by `0x6cea80`: for `SPYMIS26`
(StealTech) the thief's empire number, otherwise by dagger usage
(`0x6ce9d0`) the text as it is (0), the number times the spy's dagger
(1), or times a roll of one to the dagger (2). The last two write the product
as one character of that code (`0x6e63d0`), not as digits, so an effect that
reads a number gets 0: `TrainingDepots`, `SupportDisrupted` and
`MobilizationCenter` roll the dagger and then do and tell nothing
([original-bugs.md](../original-bugs.md)). The row's target report
becomes the effect's report; the effect takes a turn with the first-turn
flag (slot 4, which posts that report as a random event does), applies
its modifiers (slot 5) and is deleted.

**Reports**: the owner gets the row's source report naming the target
empire (`0x6ccf70`), except StealTech, whose report waits for the
stolen technology (globals `0x9c6060`/`0x9c6064`, set by the
technology-transfer effect) and names it and the empire. The original
posts only to the local player; the port posts to the owner.

**Lasting missions**: a row of more than one turn adds an entry
(`0x6cfe60`, `0x20` bytes by `0x6cdeb0`: turns less one, the row, the
spy's dagger, owner and target) in the first empty place of the table's
list (`+0x3c`). At the start of the spy step (`0x4d21f0` calls
`0x6cecf0` before the five phases) each entry with turns left loses one
and strikes again (`0x6cdf00`, the same effect with the stored dagger
and a new target roll, reporting to the target again); one with none
left is deleted and empty places at the end are dropped.

**Modifiers never count.** Empire and planet modifiers go on the target's
lists (political unit slot 50), which the ageing step empties (empire
slot 49) and refills from events, laws and specials before the economy
reads them; nothing between the spy step and ageing reads them. So
`ProductionSabotage`, `CivilTrade`, `CitizenFear` and `RepairFacilities`
only post their reports (see `docs/original-bugs.md`).

**Assassins** (`LeaderKilledP`, `EvLdrMod`, slot 4 `0x67efd0`, 2026-12-30). The
target loses 125 of the luck of a leader drawn from its entourage and hears
`LeaderKilledT` with the name; the leader is gone as the next turn starts. With
no leader nothing happens, though the owner hears of a success all the same.

**How often** (2026-12-30, `spy_reports` in `autosave_compare.rs`): one turn from
each of 1,479 saves of the original with a spy in the field, against the reports
in its next save. Everything the port had a rule for comes as often: buildings
lost 137 against 139, projects set back 442 against 414, thefts 208 against 203,
unrest 943 against 922. The two rules above were the exceptions.

**Technology theft** (pass 136; `EvTechXf`, `tStealTechnologyEffect` slot 4,
`0x680e00`; StealTech is its one row). The effect's `+8` is the victim
(slot 6) and `+9` the thief, read from the text (slot 7, a byte; 0 when
not a number). Both need research records. Three lists come from
`0x55be80` with an allowance of 5: what the victim knows (state 3: a
project complete, or a technology needing no level with a project), what
the thief knows, and what the thief is shown (state 1 with a project
not complete). The victim's known technologies the thief also knows are
erased (`0x59b820`); each one left goes in a lottery (`0x4201c0` mode 2,
weights squared, threshold `"0.2"`) with 2 balls, 3 when the thief is
shown it. With none left nothing happens. The draw (`0x420760`) is
dropped when the victim is the New Orions and it is one of `AntarX01` to
`AntarX05`. The thief's project for it is made if missing (`0x55d3c0`
state 2) and finished at once (`0x55fdf0`); an Antaran technology also
adds the thief to its artifact's holders (`0x464ba0`) and checks the
Antaran win (`0x464dd0`). The project is finished with its announce flag
off (`0x681618`), so the thief gets no `TechProjectComplete`. Then, with
the first-turn flag, the local player is compared with the victim
(`0x681701`): the victim's machine posts `StealTechT` with the technology
and the victim's name; any other sets the globals `0x9c6060`/`0x9c6064`
to the technology instead (`0x681840`). `0x6cc5e0` then posts `StealTechS`
with the technology and the victim's name (`0x6cc762`) when the local
player is the thief and the globals are set, and clears them after each
mission (`0x6cc9b7`). So both sides hear of a theft, and nobody of one
that found nothing to take. (Pass 136 read the compare the wrong way
round and had the thief never hear; corrected 2026-12-24.)

With the shipped table StealTech is 80 of the Science circle's 250 balls,
so about a third of a science spy's successful missions are thefts.

**Buildings (pass 142).** `EvBldDes` (`tDestroyBuildingEffect`, slot 4
`0x6800a0`) has an area kind as its number (`+0xc`, the mission's text:
MilBuildDestroyed 6, GovBuildDestroyed 5, EconBuildDestroyed 3,
RecBuildDestroyed 7, ScienceBuildDestroyed and MajorGovResearch 4). It
goes through the target's planets (empire slot `0x2d4`); for each with
an area of that kind (planet slot `0x490`), each region the target owns
(region slot 25) and its three area slots (region slot 33), every
building not already destroyed (building slot 5) of an area of that kind
(area `+0x8`) is a candidate. One is drawn and destroyed (building slot
6; removed at the planet's turn). The target report gets the planet
(`0x587170`) and the building's technology. The original posts it only
on the target's own machine; the port posts it to the target. Ported as
`GameState::destroy_area_building`, which removes the building at once
and takes a region of the planet's owner as the target's.

**Ships and ground units.** `EvShRDly` (TrainingDepots,
`tSendReserveShipsToDelayBox`) and `EvGrRDly` (SupportDisrupted,
`tSendReserveGruntsToDelayBox`) make that many draws among the target's
reserve ships or ground units (`+0x29c`, `+0x2b4`, empty places
included; empire slots 150 and 154, `0x67b8c0`, `0x67bce0`); a pick that
is there and not already waiting starts to wait (ships as their task
force's disbanding gives, `0x462490`, see
`ships-and-task-forces.md`; ground units 5 turns, `0x59f8d0`). The
effect (slot 4, `0x680740`, `0x680b00`) posts its target report with the
number that went, when any did. Ported (pass 140); the port's reserve has
no empty places, so its draws are among the empire's star ships outside
task forces, in ship order. `EvShADes` (MobilizationCenter,
`tDestroyActiveShips`, slot 151, `0x67b950`, effect `0x680830`) picks a
random sector of the target (empire `+0xc`) and a random task force of
it (sector `+0x70`, `+0x74`; the task force's rings are at `+0x48`, as
the save's), then for each of the count a random ring or, when it is
empty, the next (the third is never looked at, so the draws stop) and a
random ship of it, taken out (`0x4998c0`) and destroyed; the sector's
slot 70 runs after when any went. Taking a ship out ends the task force
when it has an order (`+0x20` not -1; a person's have -1): the last
colony or outpost ship, or a transport when the rest carry no troops.
It disbands (`0x49a340`) and that ship is lost without being counted. A
transport taken out of one that still carries troops drops any it has
no room for (`0x49ba50`). Until protocol 55 the port had this the wrong way
round: a person's task forces ended so and a computer's did not, and the troops
aboard were lost. Ported (pass 141) as
`Fleets::destroy_drawn`, over the target's task forces in order. The other unit classes (`EvShADly`, `EvShRDes`, `EvGrADly`,
`EvGrADes`, `EvGrRDes`, slots 149, 152, 153, 155, 156) no table uses.
(tEmpire's vtable is `0x926958`.)

**In the port** (`moo3_sim::spies`): `rules::spies` reads the table
(`SpyRules::activity`, `missions`); `draw`, `with_dagger`, `strike` and
`lasting_turn` act on the galaxy through `spies::Host`, which the state's
event host implements (`GameState`'s `EventHost`). Research sabotage
(`EvResSab`) picks among the target's projects within reach with an
allowance of one and raises the pick's cost by half, as the random event
does. Theft follows `0x680e00`; `StealTechT` is posted to the victim and
`StealTechS` to the thief.

Then, after the reports and the lasting entry, the scandal (below).

## Pass 137: scandals

After a mission (`0x6cc5e0`) the owner's office (empire slot 175) runs
its scandal slots with the mission's `CoverUpRating` and `ScandalFactor`.
The office's vtable as Ghidra counts it starts at `0x92907c` (slot `n` at
`+4n`): slots 56 `0x68a5b0`, 57 `0x68a790`, 58 `0x68c250`, 59 `0x689ed0`,
60 `0x68cad0`, 61 `0x68d020`, 62 `0x68cbc0`, 63 `0x68ce90`. The rolls use
the spies' stream (`0x9d8d94 + 0xb0`). The port is `Dice::scandal`.

**Tables** (`SpyScandals.txt`, `0x6d14d0`, by position; a table with the
wrong row count or too few columns stays empty):

| Table | Where | What |
|---|---|---|
| `Cover Up Formula` (5 rows) | `+0x4a0`, fixed | internal security multiplier, government offices divider, big leader divider, double agent adder, total multiplier |
| `Cover Up By Press Freedom` (6) | `+0x4c8` | Free to Banned |
| `Political Fallout` (6 rows, 7 columns) | `+0x4e0` on | the `DieSize` row (a byte), then for Slight to Major: highest roll, faction die (byte), faction mod, unrest die (byte), unrest mod |
| `Attribution Lottery` (6, 3) | `+0x594` | balls for rightly accused, a known enemy accused, none accused, by certainty; an empty cell is 5 |
| `Diplomatic Fallout` (5, 5) | `+0x530` on | casus belli die and dice, relation die and dice, offended core reaction |
| `Additional Political Fallout` (5, 2) | `+0x5f4`, `+0x608` | social state hit, government legitimacy die |

`Scandal Attribution Press Mods` (`SpyMissionDieMods.txt`, `+0x5dc`)
adds to the attribution roll by the owner's press freedom. `Misc Cover
Up and Scandal` is not read here.

**Press freedom** is the empire's `+0x20c`, order 22 with setting 2
(`0x678d40`, which takes any number; slot 164 reads the settings back,
slot 107 returns press freedom alone). The constructor (`0x6714a0`)
leaves it at 0 (Free). Then the starting government (`0x685140`, empire
slot 74, also run for a breakaway empire) sets it to 1, and `+0x210` and
`+0x211` to 4. Every empire in the samples has 1, the New Orions too.
The port keeps it as `Empire::press`, read from saves (`+0x1fc` block,
fifth word). Every empire starts at 1 (`empire::START_PRESS`, pass 144),
and the order is `Command::SetPressFreedom`, which refuses more than 5,
the last row of the press table.

1. **Cover-up** (slot 57). With no target the mission stays hidden. The
   sum is: the ability of the leader in the target office's first job
   (kind `0x20`, office `+0x68`); the ability of the leader in the
   owner's first ministry job (kind `0x26`, empire slot 173) over the
   first multiplier; the owner's ruler's ability (empire slot 12, leader
   slot 19) over the big leader divider; the target office's setting 1
   (`+0x18`, 1 from the constructor `0x689270`, order 9 for row 1); and
   the owner's press value. Each quotient
   truncates; the sum times the total multiplier, truncated, is the die.
   The roll is 1 to the die; at most the cover-up rating means a scandal.
   The rows the original reads are not the ones the sheet names: the
   internal security leader's ability is not multiplied by row 0, the
   government offices leader's is divided by row 0 instead of row 1
   (`Gov Offices Ability Divider`), and row 3 (`Double Agent Adder`) is
   never read (`original-bugs.md` row 88). Ported as
   `spies::cover_up_total` (2026-12-18), with the leaders of
   `leaders::Jobs`.
2. **Level** (slot 58): a roll of 1 to `DieSize`, plus the cover-up roll
   over 5 rounded up, plus the scandal factor, less the target's ruler's
   ability and its office's setting 1. The first level whose highest roll
   it does not pass, Slight (0) to Major (4).
3. **Political fallout** (slot 63): a faction roll (dropped), then an
   unrest roll plus the unrest mod; for Significant, Big and Major that
   becomes `EvEmpMod` `MdUnrest-=` on the target with the report
   `CitizenFearT` (slot 59, with the target's capital: 13 in 70 turns of
   the saves). Its modifier goes on the list the ageing step empties.
4. **Attribution** (slot 56): the `SpyDieRolls` scandal row, with the
   spy's modifier (slot 4) and the owner's press mod when there is a
   target. Outcomes 0 to 4 are certainties 0 to 4, 6 is 5 (blame shifted),
   5 and anything past the table mean no attribution. Then slot 61: a
   lottery (weights as they are; the `"0.2"` threshold is cleared, `0x68d0c7`) over the certainty's
   three columns. Rightly accused stores the owner but falls through to
   the exit that blames nobody; a known enemy is a second lottery over
   every other empire (living or not) the target has no record with, at
   2 balls each (the weight is minus the relation and casus belli bands,
   which only a missing record makes positive); none accused blames
   nobody.
5. **Nobody blamed** (slot 60): `SocState +=` the social state hit and,
   with a die above 0, `GovLegit -=` a roll, both on the target's list
   (empire slot 50), which ageing empties.
6. **Someone blamed** (slot 62): `CasusBel -=` and `DiploPts -=` the sums
   of the level's dice, then `BaseCore +=` the core reaction when above
   0, applied twice as the target's view of the accused (`0x5bec40` after
   each addition, the list kept). The relation counts only `+=`
   (`0x5b1fa0`, `0x5b4b50`), and the shipped reactions are 0 or less, so
   nothing changes. A Significant, Big or Major scandal sets `0x8000`,
   `0x4000` or `0x2000` on the target's side flags (`+0x28`) when the two
   have a record, which a blamed stranger never has.

So a scandal only rolls dice; see `docs/original-bugs.md`, row 25. The
reports `ScandalCorrect`, `ScandalLie` and `ScandalAccuser` are in
`Sitrep.txt` but nothing in the program names them.

### Not ported yet (pass 145): inputs from other parts of the game

* **The leaders' spy skills** (the edge, `0x689600`) and **the leaders
  in the office's and the ministries' jobs** (the cover-up): ported
  2026-12-18 with the empire's other jobs (`leaders.md`).
* **The empire's cost factor** (`+0x28`): empire slot 352 (`0x6745a0`),
  run by the empire's turn (slot 44). It starts from the
  empire's people (slot 19) over its planets (slot 53) against the first
  threshold (`0x95c148`, two square roots), times the planets against the
  second (`0x95c150`, one square root), adds the `HFofGovt` modifiers
  (`0x418260`, `0x418440`), and is held between 0.01 and 50.
  Planets (`tPlanet` slot 43), systems (slot 74), building costs
  (`0x664a70`), empire slot 336, spy upkeep (`0x6ccc50`) and the office's
  item 1 read it. Ported in pass 172 ([`economy-turn.md`](economy-turn.md),
  "The Heavy Foot of Government").

### Pass 139: what is left is mostly dead or the screen's

* **Spy rings.** `SpyRingRolls` and `SpyRingMods` are read into the spy
  rules (`0x6d0d00`, `+0x124` and `+0x128` on) and nothing reads them
  back: no code in the spies', the office's or the empire's range uses
  those fields. There are no moles anywhere in the program.
* **Disinformation and covert operations points.** `IntelligenceSpending.txt`
  is read by `tFunnelTables` (`0x688d00`, the game's `+0x6c`): cost per
  point by press freedom or political economy and the funnel level, and
  the centralization penalties. The office turns AU into points with
  them (slots 17 to 19, `0x68d3f0`, and 27 to 29, `0x68e0a0`), but only
  the screens call those slots. The spending rows that order 9 sets
  (`+0x8` to `+0x1c`) are read inside the office only by slot 20
  (`0x677200`), which the scandal uses for its setting (ported, pass
  143).
* **The office's three items** (`+0x20`, 16 bytes each, order `0xb`;
  slots 21 to 24 and 67, with a cost of 15, a cost by sectors, and a
  third) and the per-turn roll that counts them against each empire
  (slot 23, `0x68d910`, through slot 22's d100 under a chance from
  `0x689200`): no caller of slot 23 or 67 was found, here or after the
  empire's office getter (slot 175).
* **Spies freed** (office slots 64, `0x689fa0`, and 68, `0x68e4f0`):
  ported. They run for both sides when two empires lose contact
  (`0x5b1c20` with 0, after the AIs are told) and between a dying empire
  and every other (`0x5c0670`, with the senate seat). Each side's spies
  in the other's prison die, the owner told `SpyDeadImprisonedKilled`
  (the spy, the jailer) and the jailer `SpyDeadImprisonedKilledE` (the
  owner) through `0x68dc60` with reason 2; then each side's spies whose
  target is the other go to the bench, keeping their target and orders.
  Slot 65 (`0x68a240`, recall from the field) has no caller.
  `moo3_sim::spies::cut_off`.

### The AI's spies (pass 138)

**Wrong, by a played game (2026-12-17).** The original auto-played a
game to turn 100: by turn 100 its computer empires had 1 to 5 spies
each and a full training line, and several of those spies had a target
and were in the field or in prison. The paragraph after this one is
what pass 138 found; it missed the caller below.

**The computer sends spies (7.4, 2026-12-17).** The administration's
fourth ministry (`+0x38`, made by `0x623030`, vtable `0x9220ac`) is
`tAIIntelligence` by its type name, not `tAICommerce` as `ai.md` had
it. Its slot 9 (`0x623180`) runs in the administration's slot 9
(`0x65e570`), after the finance adviser, and calls office slot 32
(`0x68a100`) itself with its last argument 0, so the order `0x1d` is
sent as a person's would be. Nothing runs for a person (player type 2).

1. It sends at most the spies on the bench (`0x68ca90`) less half
   (towards zero) of the office's places (slot 15), and stops if that is
   not above 0.
2. Two squared lists (floor `"0.2"` at `0x92209c`, largest share `"0"`).
   For each other slot with a player and a relation record on this
   side (`0x5b3700`): `w` is a third of minus its casus belli (fixed
   point, `0x6f4da0`), plus 20 when it is the empire this one means to
   fight (the AI player record's `+0x18`, see `ai.md`, "Choosing an
   enemy"). For an empire that exists, with `c` the artifacts it holds
   that this one does not (`0x4649b0` lists), `w += 10c`; with the
   Antaran win on (game `+0x31`) `10c` more, and `10c` more for each of
   the conquest (`+0x30`) and diplomatic (`+0x32`) wins that is off. The
   second weight is `w` plus five times (this one's known technologies
   less that one's), each counted by `0x55be80` (state 3, allowance 5).
   Each goes in rounded up (`0x6f3bb0`) when above 0: `w` in the first
   list, the second in the second.
3. With either list filled, the office's spies in order (slots 15, 16)
   while fewer than the most have gone: a spy on the bench of the
   Science circle (6) draws (`0x420760`, the AI's stream `0x9d8ec8`)
   from the second list when it has anyone; any other, or a Science spy
   when the second is empty, from the first when it has anyone. A draw
   of another empire that exists gets the insert order (slot 32) and
   counts.

The port's is `ai::send_spies`, right after the finance adviser.

**Saved spies (7.4, 2026-12-17).** The office's save (`0x606390`): the
risks by slot (`+0x6c`, 32), the places (`+0xf0`) and each spy by place
(`0x6cc5a0`, `0x614ad0`), the training line (`0x615030`; each recruit
`0x614e50`: circle, turns, turns left, cost, loyalty, then four bytes),
and the edge (`+0x110`, 32). A spy is saved field by field from `+4`
(the table above), its name text after the skills; luck may be below 0.
`original::spies` loads them all; the edge is worked out again.

Pass 138 had: computer empires never send spies out. The orders to insert, extract
and retire (`0x1d`, `0x1c`, `0x1e`) are made only by office slot 32
(`0x68a100`, the screen's insert) and slot 36 (`0x68d5d0`, which sends
the screen's pending commands at spy `+0x68`), and no AI function calls
either; spy `+0x78` is set to 1 only by the order handler
(`0x689d60`). The office's own settings (orders 9 to 13: the spending
rows, `+0x50`, the items at `+0x20`, `+0x58` and the per-empire risks
at `+0x6c`) are sent only from the screens (tEmpire slots 158, 161 to
163) and `0x5ad010`. So a computer empire's spies only train and wait
at home, where they defend. What it does is set the intelligence
budget: the finance adviser's spy money (`ai.md`, "Spy money"), now
ported.
