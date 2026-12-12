# Intelligence and spies

Plan item 5.5. Each empire has an intelligence office
(`tIntelligenceOffices`, vtable `0x929074`, at empire `+0x26c`) with its
recruits in training and its spies. The spy record's functions are at
`0x6cc4c0` to `0x6ce900`, the tables' at `0x6ced70` to `0x6d28a0`. The port
is in `crates/moo3-sim/src/spies.rs`, its tables in
`crates/moo3-data/src/rules/spies.rs`. The notes are in our own words; no
decompiled code is kept in the repo.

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
  `SpyRingMods`, `CompCivSpyMod` and the press mods (not used yet).
* `SpyNames.txt` (`0x6d1ac0`): `OperativeNames`; `+0x120` is the count.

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
| `+0x4c` | name row |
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
   (computed by empire slot 352, `0x6745a0`, from the economy; not ported,
   read as 1), rounded up (`0x6ccc50`).
2. What is left of the budget (budget less upkeep) trains recruits: a
   circle of 1 to 8 (1 to 10 when empire slot 211 finds something; not
   identified), capped at 6; its cost is the training cost times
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
10, 70 and 20 balls for down, none and up, squared, with the 0.2
threshold, which leaves "down" out). Then the skills (`0x6cd290`): a draw
of 0, 1 or 2 from the same 10, 70, 20 (so 1 or 2), then that many skills
from balls per skill (`ByMission`, plus the circle's `ByCircle` row,
merged by skill), each drawn skill taken out. Last a name not used by
another spy of the office (a roll, then the next free name).

Orders (office slot 1, `0x689c40`): `0x2a` recruits a circle, paying its
cost first (a full line keeps the money); `0x2b` cancels a recruit,
refunding its cost times the turns it had left over its time
(`0x6cd8c0`); `0x1d` insert into a target, `0x1c` extract, `0x1e` retire.
`9` to `0xd` set the office's spending rows, operation points and targets
(not ported).

### The start of an empire's turn (office slot 11, `0x68c8b0`)

Empire slot 44 calls it before its other work.

* **Edge** (`0x689600`, `+0x110`): the owner's `SpOff` (plus its leaders'
  spy skills, not ported) less each other empire's `SpDef`; 0 for itself,
  `SpOff` for an empty slot.
* **Risk** (`0x689810`, `+0x6c`), 0 to 3 per empire: 0 unless they have a
  relation that is not enforced peace. Then a sum: the casus belli band
  and the relation band (meant to add -3 to 3 each, but the original
  compares the band numbers, 0 to 16, with relation values such as 170,
  so both always add 0), the side's `+0x30` (0 → -1, 1 to 3 → +1 to +3;
  not identified, ported as 0), the rankings (not ported), and the edge
  (a negative edge over 5, a positive one over 10, rounded). The sum over
  4, toward zero, clamped.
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

### The dice

A roll is `[1, die]` plus the spy's modifier (`0x68e2a0`), matched to the
row's outcomes. The modifier: each skill's `SpyMissionRollMods`, the edge
over the target (slot 0 without one), cloak and dagger times their
`MiscMissionRollMods` columns (0 and 10), the owner's operation points
(`+0x58`) times column 9 (not ported), the target's oppression plus its
bench spies over the reserve, rounded, times column 1, 2 or 3 by
government (Unique and Hive; Despotism, Corporate and Unification; the
rest; with no target 2 times column 3), and fingered times column 8.
Insertion and extraction add `SpInsert` less the target's `SpRepel`.

Two checks recur: a d150 (`0x68a2b0`) under twice the experience, twice
cloak plus dagger, 10 when the target's risk is 0 (else -5), luck,
loyalty, 10 for Fully Indoctrinated, 5 for Old School, less the target's
pressure (as above), plus the edge; and the saving roll (`0x68a420`), the
`SpySavingRolls` die under luck, half of cloak plus dagger, the skill
bonuses, less the pressure, plus the edge.

The outcomes chain into each other; the port's `Dice` follows each table:
insertion (slot 44) and extraction (41) lead to evasion (40), papers (45)
or fingering (42); papers fail into evasion or capture (38); capture leads
to squeezing (47), escape (39) or loss; squeezing ends in prison, loss
(the target's office counts the catch) or nothing; prison (43) wears down
luck and loyalty and may lead to escape; the secret police (46) and the
mission (37) start their own chains. A spy lost partway through a chain
still has its later steps rolled (the original writes to the freed
record); the port rolls them too, so the dice stay in step.

### Not ported yet

What missions do (`SpyMissions`, `0x6cc5e0`), scandals and their
attribution, disinformation, moles and spy rings, operation points and
the office's spending rows, the leaders' spy skills, the empire cost
factor, war and peace releasing prisoners (slots 64, 65, 68), and the AI's
use of spies.
