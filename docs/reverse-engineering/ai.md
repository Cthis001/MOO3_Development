# The AI: who runs it, when, and its ministries (pass 58, first look)

Plan item 5.8. This pass finds where the AI runs in a turn and what each
ministry is. Nothing here is ported yet, apart from the ruler check
(`leaders.md`) and the AI's research split (`research.md`).

## Player types

The game's player table (`[0x9d8d94 + 4]`, one int per slot) holds 0 for
an empty slot, 2 for a person and 3 for the computer. `0x4adaf0(slot, 3,
...)` makes a computer empire: the New Orions (`new-orions.md`) and the
quick start's opponents.

## Every empire has an AI player

The AI player table (`0x959684`, length `0x959680`, read by `0x654a30`)
has one entry per slot: `+0` its `tAIEmpire` (found on first use by a
dynamic cast of the empire's `+0x18`), `+4` the player record (its `+4`
is the `tEmpire`), `+8` the slot. People have one too: the ministries
also run for them, as advisers and for what they hand over to their
governors.

`tEmpire` makes its `tAIEmpire` (`0x61da10`, stored at `+0x18`). The
`tAIEmpire` (`0x48` bytes, vtable `0x921b84`) holds the empire at `+0x28`
and four ministries:

| Offset | Ministry | Made by | Holds |
|---|---|---|---|
| `+0x2c` | `tAIForeignOffice` | `0x620470` | diplomacy |
| `+0x30` | `tAIMilitary` (`0x300` bytes) | `0x623980` | ships, ground troops, sector admirals |
| `+0x34` | `tAITerritorialAdministration` | made later | `tAISystem` and `tAIPlanet` per system and planet |
| `+0x38` | administration (`0x65e330`, vtable `0x9246d0`) | `0x65e330` | the home ministries below |

The administration holds `tAIResearch` (`+0x30`, `0x654ac0`),
`tAISecurity` (`+0x34`, `0x65bea0`), `tAICommerce` (`+0x38`,
`0x623030`), `tAISocietalRelations` (`+0x3c`, `0x65c250`), `tAIBudget`
(`+0x40`, `0x61c3c0`) and `tAIStatisticsBureau` (`+0x44`, `0x65c0e0`).
`tAIPersonnel` and `tAICensor` also exist.

Every AI object shares a base (`0x921508`, slots 2 to 17); its own slots
are 1 (start of turn), 9 (think) and 10 (send the requests it gathered,
then clear them with `0x61c260`). Most home ministries leave 9 and 10
empty; `tAIResearch` does all its work in slot 10.

The base keeps two lists of `0x18`-byte requests: `+0x4`/`+0x8`, what
this object asks of others this turn (cleared by `0x61c260`), and
`+0x14`/`+0x18`, what others asked of it (slot 11, `0x61b650`, appends).
`tAIEmpire` gathers its ministries' requests in `+0x40`/`+0x44` and
`0x620180` hands each to the ministry that owns its job: the empire's
slot `0x2b4(1)` job goes to administration's research (`+0x30`), slot
`0x2b8(1)` to administration's `+0x38`, else (when the empire's slot
`0x2c4` is set) to the foreign office. A research request's `+0x10` is
its weight in the research goal lottery. The base's slot 2 (`0x61b190`)
queues order 83 (or 82) for a job with nobody in it; slot 14
(`0x61b310`) queues order 21 with a value times 1000; slot 15
(`0x61b3e0`) counts down each kept plan entry (`+0x59`).

## When the AI runs

* **Computer empires**, in turn step 2 (`0x4ac3c0`, collecting orders):
  on every machine, for each slot other than the local player's whose
  type is 3, in slot order, the slot becomes the acting player
  (`0x4ae130`), its AI player runs (`0x654780`), and its orders join the
  turn like a person's. A remote person's slot that the host takes over
  runs the same way while it is waited for (`0x4c4ce0`).
* **The local person** runs their own AI player when their turn opens
  (`0x4ac4b0`, from `tGameStatePlayingGame` slot 3), so what the advisers
  order is in that person's buffer.

The AI player (`0x654780`):

1. Reseeds the AI stream `0x9d8ec8` from the turn's seed table entry for
   the slot (`0x4ae700`: the table at `+0x34`, three bytes at
   `(slot mod 1024) × 3`).
2. Checks the empire still has a capital (`0x6549d0`, below). If not, it
   stops.
3. `0x61de50` clears a flag; the policy step (`0x620260`, "AI Player
   Policy": the empire's slot 13 and `0x65d520` with its species family
   `+0x80` and government `+0x90`).
4. `tAIEmpire` slot 1 (`0x61e0b0`): the ruler and leader checks
   (`leaders.md`), then each of the four ministries' slot 1.
5. Slot 9 (`0x61e230`): the empire's slots `0x434` and `0x414`, the
   territory's think (`0x48`), `0x6378a0` (every 16 turns for a computer
   empire: `0x637da0` and the empire's slot `0x110`), for a computer
   empire `0x61e300`, then `0x61e6d0`, then administration, foreign office
   and military slot 9, then `0x620180` (hands the gathered requests to
   whichever ministry owns each).
6. Slot 10 (`0x620100`): each ministry sends what it gathered (foreign
   office, military, territory, administration, in that order).
7. A computer empire only: `0x653f90` (more ships, from the Antaran and
   victory settings), `0x654120` (from turn 11, when the game allows it:
   choose an empire to fight), and `0x6202b0`. For the New Orions' slot,
   also `0x638630`.
8. If the empire's turns until its money runs out (slot 281, `0x464`) is
   0, order 96 is queued; a local person with fewer than 11 turns left is
   told so (`EmpireBankrupt`).

## The capital check (`0x6549d0`, also at the end of every turn)

The turn's last state method (`tGameStateProcessGameTurn` slot 18, after
ground combat)
runs `0x6549d0` for every slot that has an AI player. `0x61de70` returns
true when the empire's capital (empire slot 85, `+0x84`) is still its
own. Otherwise, over the empire's planets (slot 181's list), it scores
each that is its system's main planet (system `+0x1c`) and has at least 5
people (planet slot 19, the regions' populations): `2 ×` the people,
`+10` unless planet slot 300 (`0x6a6420`) is true, `+` planet `+0x168`
(the unrest and morale total, slot 279) `/ 100` (unsigned), `- 10 ×`
planet `+0x14c` (slot 177). Slot 300 is false for a planet in the
capital's system, or when planet slot `0x538` is false, or when
`+0x168` is above 250. A planet scoring above the best so far (which
starts at 0) is taken when it has a building of kind 5 (slot 226 counts
them) or any region passes region slot `0x7c(0, 0, 1)` (slot 270). The
one taken, or the first planet in the list when none is, becomes the
capital (slot 341, `0x675c00`, which also moves the seat of government).
With no planet at all it returns false, and the empire dies
(`0x4ae1b0`, reason from slot `0x15c`; see `victory.md`).

Not ported: the port does not use the capital after the game starts, so
a moved capital would change nothing yet.

## The research ministry (`tAIResearch`, slot 10 `0x654ee0`)

It works on the empire's research record (slot `0x54c`, `+0xc` the
research index) and the research object (`[0x9d9148 + 0x40]`).

1. The first time, `0x6552c0` builds the shared slider curves (seven
   tables of 100 entries, two of them random on the AI stream).
2. Lists of technologies by state (`0x55bfe0`, `0x55be80`, `0x55bc50`).
3. **A goal.** `0x656070` puts each of the ministry's plan entries (`+0x14`
   entries of `0x18` bytes at `+0x18`) in a lottery (`0x4201c0`, weight
   squared) with weight `entry +0x10` plus the job's leader's bonus minus
   its political unit's value, and three more tickets (`0x655650`): the
   deepest and the shallowest of the projects shown, by how far their
   fields lag, and one to keep the last goal. A draw (`0x420760` on the
   AI stream) picks the goal; with no requests only the three extra
   tickets exist, none of them is a goal, and the draw only uses up a
   number from the AI stream. A new goal (`0x6588c0`) that no shown
   project serves leads to `0x656390`: the projects that would lead to it
   (`0x656620` scores them by `AchievetPoliticalUnit` and their weapon,
   missile and ground unit stats), and the one whose fields lag least is
   started (`0x6574c0`, "TechStartProject").
4. **Sliders** (`0x6577a0`, pass 59): split this turn's points with the
   current sliders (`0x55c930(empire, 0, 0, 0, points, 0)`, ported) and
   copy every open field's and school's slider. Each school's even share
   is `100 / its open fields` for its fields and `100 / schools` for the
   schools (fixed point, truncated; `0x6575d0`; the map's first word is
   its size). Bands (`0x6583e0`, the slider ± `10 - ministry +0x40`, kept
   within 0 to 100) are made only for the fields and schools this empire
   has already ordered this turn (orders 58 and 57 in its own buffer,
   `0x61b6c0`), so a computer empire has none. The goal's fields are
   pushed up by 10 (`0x658130`, `0x6582c0`). Then each field, and after
   them each school, has a 40% chance (a roll of 1 to 100 above 60) of a
   nudge of `r - 8`, `r - 6` or `r - 3`, with `r` from 1 to 11, as its
   slider is above, at or below its even share (a field with no school
   gets `r - 6` and does not move). Moving a field (`0x658130`) keeps it,
   unless forced, between a third of its share and twice it, then within
   its band, and at least 0. Moving a school (`0x6582c0`) keeps it, unless
   forced, between 10 and twice its share, then within its band; these
   bounds are compared unsigned, so a school pushed below 0 jumps to the
   top; then at least 0. Then each school's fields, and then the schools,
   are brought back to 100 one point at a time from the first, turning
   back on an overshoot; a round where nothing moves forces the rest
   (no bounds); at most 10,000 rounds, counted across all the fields'
   schools together and again for the schools.
5. **Orders** (`0x6585a0`): for a computer empire, or any empire on turn
   1, order 58 for every field and 57 for every school with the new
   slider, then order 93 with the turn's points (the split again); then
   order 19 with the goal (`+0x78`) and its weight (`+0x80`).

## In the port

`crates/moo3-sim/src/ai.rs`. The AI's orders are made from the state at
the start of the turn, before anyone's orders are applied, for every
computer empire in id order, from the empire's own AI stream; the
diplomacy answers come first, then the research ministry. The research
ministry splits last turn's points on a copy, nudges and rebalances the
sliders as above, and orders every field's and school's slider (raw, as
orders 58 and 57 with their last argument 1 are) and then the split
(`SplitResearch`, order 93). The empire's research turn spends along that
split. Not ported: the goal (it needs the other ministries' requests, so
a computer empire has none), order 19, the slider curves (`0x6552c0`, not
read by the sliders), and the advisers' orders for a person.

After the research ministry each owned planet's governor runs, by star
then orbit, for economy areas only (`crates/moo3-sim/src/governor.rs`,
pass 62; see [`planet-governor.md`](planet-governor.md), "In the port").

Economy areas a planet builds go where the AI planet's region score puts
them (`0x651800`, `0x64fa40`), for people and computer empires alike; see
"Building economy areas" in [`economy-turn.md`](economy-turn.md) (pass
60). The territory ministry's planet governor (tAIPlanet slot 18,
`0x64f4a0`, which chooses what to order from `AIPlanet.txt`'s
`PlanetAIValues`) is traced in [`planet-governor.md`](planet-governor.md)
(pass 61).

## What a port needs, in order

1. The driver: an AI pass in `GameState::advance` that, before the
   orders are applied, runs each computer empire in slot order with the
   AI stream reseeded per slot, and turns what it decides into ordinary
   `Command`s in that empire's buffer.
2. The capital check at the end of each turn.
3. The research ministry's goal, which needs the ministries' plan
   entries (orders 34, 35, 66 to 71) and the AI's lottery. Its sliders
   are ported.
4. The territory (planets' builds and settlers), military, foreign office
   and the rest, each in its own pass.
