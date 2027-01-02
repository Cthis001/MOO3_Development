# The AI: who runs it, when, and its ministries (pass 58, first look)

Plan item 5.8. This pass finds where the AI runs in a turn and what each
ministry is. Nothing here is ported yet, apart from the ruler check
(`leaders.md`) and the AI's research split (`research.md`).

## Player types

The game's player table (`[0x9d8d94 + 4]`, one int per slot) holds 0 for
an empty slot, 1 for a person not set up yet, 2 for a person, 3 for the
computer and 4 for a computer that another machine runs (a guest has every
computer empire as 4). `0x4adaf0(slot, 3, ...)` makes a computer empire: the New Orions (`new-orions.md`) and the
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
`tAISecurity` (`+0x34`, `0x65bea0`), `tAIIntelligence` (`+0x38`,
`0x623030`; its type name says so, though earlier notes called it
`tAICommerce`, and its slot 9 sends spies out: `spies.md`), `tAISocietalRelations` (`+0x3c`, `0x65c250`), `tAIBudget`
(`+0x40`, `0x61c3c0`) and `tAIStatisticsBureau` (`+0x44`, `0x65c0e0`).
`tAIPersonnel` and `tAICensor` also exist.

What the home ministries do (pass 68): each one's slot 1 checks its own
leader's job (the empire's slot `0x2b4` or `0x2b8` with a job number)
and, when nobody holds it, sends order 83 for a plain leader (AI slot 2).
Budget and security also run their children's slot 1 (budget holds
commerce at `+0x30`; security holds the censor `0x61c7d0` at `+0x30` and
personnel `0x6425c0` at `+0x34`). Slots 9 and 10 do nothing else. Plain
leaders give no modifiers, so in the port the home ministries have
nothing to do; the foreign office's slot 1 does the same for its jobs,
and its senate play runs after the ministries (`senate.md`, "The AI in
the senate").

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
(`0x61b310`) queues order 21 with a value times 1000 (nothing calls it); slot 15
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
   empire `0x61e300` (oppression and war footing, "The war footing"
   below), then `0x61e6d0`, then administration, foreign office
   and military slot 9, then `0x620180` (hands the gathered requests to
   whichever ministry owns each).
6. Slot 10 (`0x620100`): each ministry sends what it gathered (foreign
   office, military, territory, administration, in that order).
7. A computer empire only: `0x653f90` (an Antaran expedition, "Antaran
   expeditions" below), `0x654120` (from turn 11, with the conquest win
   on: choose an empire to fight, "Choosing an enemy" below), and `0x6202b0`. For the New Orions' slot,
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

**Pass 106, the details.** `0x61de70` reads the empire's capital through
slot 85 (`0x154`) and compares its owner (`+0x14`). The pieces of the
score:

* The people are planet slot 19 with kind 0 (`0x4c(0, 0)`), and the
  planet counts only with more than 5 (`0x6f44d0` is "above").
* Slot 300 (`0x6a6420`) is true only when slot `0x538` (`0x6a6320`) is
  true, the old capital's system is another, and `+0x168` is at most 250.
  Slot `0x538` is true when the planet's system holds more than one
  political unit, or a system one lane away (the system's lane list,
  `+0x44`) holds more than one, or exactly one that is another empire's.
* `+0x168 / 100` is added as an integer (`0x6f4d30`).
* `+0x14c` is the highest unrest state of the planet's regions: planet
  slot 359 (`0x699630`, the planet's unrest turn) runs each region's
  slot 3, which returns the region's state, and keeps the highest.
* Slot 226 (`0x6ae960`) with 5 counts the planet's general areas of type
  5: government.
* Slot `0x438` (`0x6a30a0`) asks each region's slot `0x7c` (`0x6bc6e0`)
  with `(0, 0, 1)`: two general slots, less the planet's zoned places
  for that region that are not built (region slot `0x6c`, `0x6bc5f0`,
  over planet slot `0x378`; planned and queued alike), less each slot
  that holds an area; true when above 0.

The move is slot 341 (`0x675c00`) with 0: it sets `+0x84` and `+0x88 =
4` and tells the new capital's system (`0x6d44b0`); the seat of
government moves only when the third argument is 1, which this call does
not pass.

Ported in `crates/moo3-sim/src/capital.rs`, run for every living empire
after the turn's ground combat, and again as the next turn opens, where the
original's computer players look (`0x654780`): a capital lost to a conqueror goes
only at the ownership check, after the first look. The capital is `Empire::home` (its star)
and `Empire::capital` (its orbit), the homeworld at the start. The port's
approximations: political units are the empires owning planets at a
star (5.10 found the original's star lists hold more, see
`planet-governor.md`); neighbours are lanes, off-road links and
wormholes. The main planet is the one the system's tax goes to
(`ai::main_planet`). An empire with no planets is left to the
turn's deaths (`victory.md`) instead of dying here. The planet governor's
imperial seat follows the moved capital.

## The research ministry (`tAIResearch`, slot 10 `0x654ee0`)

It works on the empire's research record (slot `0x54c`, `+0xc` the
research index) and the research object (`[0x9d9148 + 0x40]`).

1. The first time, `0x6552c0` builds the shared slider curves (seven
   tables of 100 entries, two of them random on the AI stream).
2. Lists of technologies by state (`0x55bfe0`, `0x55be80`, `0x55bc50`).
3. **A goal.** `0x656070` puts each request (`+0x14` entries of `0x18`
   bytes at `+0x18`) in a lottery (`0x4201c0`, weight squared) with up to
   four tickets that stand for nothing (`0x655650`), and draws one
   (`0x420760` on the AI stream). A request that wins and that no
   project under way serves either becomes the goal's tag or picks a
   shown project to lean the sliders toward (`0x6588c0`, `0x656390`). See
   "The research goal" below.
4. **Sliders** (`0x6577a0`, pass 59): split this turn's points with the
   current sliders (`0x55c930(empire, 0, 0, 0, points, 0)`, ported) and
   copy every open field's and school's slider. Each school's even share
   is `100 / its open fields` for its fields and `100 / schools` for the
   schools (fixed point, truncated; `0x6575d0`; the map's first word is
   its size). Bands (`0x6583e0`, the slider ± `10 - ministry +0x40`, kept
   within 0 to 100) are made only for the fields and schools this empire
   has ordered in the last turns (orders 58 and 57 in its kept records,
   `0x61b6c0`, about 10 turns), so a computer empire has none, and a
   person's sliders are not sent after turn 1 anyway (`0x6585a0`). The goal's fields are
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

## Settling new planets (the military ministry, pass 64)

`tAIMilitary` (vtable `0x922730`) runs in slot 9 (`0x6242e0`, the
gathering step) and slot 10 (`0x624380`). Slot 9 runs, for every empire
but the New Orions, `0x626900`: `0x626980`, `0x626ad0` (colony task
forces on the player's own list), `0x626fa0` (outposts, same),
`0x6272e0` (colony ships in a system), `0x6274c0` (new colony task
forces) and `0x627e30` (new outpost task forces). Slot 10 sends ship
requests (`0x6296c0`, empty in the shipped game), deploys ships
(`0x62d5d0`), scraps the New Orions' spare warships (`0x639640`,
[new-orions.md](new-orions.md)), ground troops,
then the sector admirals.

**Three lists.** The player's colony targets (military `+0x1dc`, orders
66 to 68) and outpost targets (`+0x1e8`, orders 69 to 71) are a person's,
switched from the Planets tab ("Colony and outpost targets" below). The AI's own list is a vector of `tColonyRequest`s (vtable
`0x9228a8`; military `+0x1d0` count, `+0x1d4` items): the planet (`+4`
star, `+5` orbit, `+6` moon), an id (`+0x10`), the empire (`+0x14`),
species and race filters (`+0x15`, `+0x16`, both `0xff`) and a state
(`+0x18`: 0 free, 2 taken; order 34 sets it, order 35 drops the request).
`0x624670` adds one, to the first empty slot, when an empire's scan of an
unowned planet is raised (planet slot 167, `0x698050`, and from planet
slot 45); planet slot 169 (`0x698280`, a new owner's full view) drops the
planet from every empire's list (`0x624e90`).

**How long a request stays taken (plan 9.72).** The military's two senders
(`0x6272e0` for system ships, `0x6274c0` for task forces) give order 34 with
state 2. A task force's landing (`0x49aef0`) sets the state back to 0 as it
starts, so the planet is open again even when the colony does not hold. A
system ship's landing never does: its planet stays taken until it has had an
owner. The saves agree: taken planets with no ship on the way are all in
systems where the empire lives. The port keeps only the system ships' planets
in `Empire::settling`, reads them from a loaded save, and drops one when it
has an owner.

**When it may settle (pass 161).** `0x626900` and the sector admirals
ask the empire first (slot 345, `0x626970`: the byte at `+0x2f8`). The
byte is clear in a new empire. Each empire's turn (slot 44, `0x6736f0`,
at `0x673926`) sets it: while the turn number is below 9 and the byte
is clear, an empire with a capital sets it and then clears it again if
any star at the other end of a star lane from the capital's star (lane
slot 23 giving 0; an off-road link gives 2 and is skipped) is not
explored by the empire (star slot 51 below 2). From turn 9 it is set
whatever the map says. Once set it stays set. The turn does this before
its ships explore, and the military reads the byte when the next turn
opens, so an empire waits one more turn after the one that explored the last
neighbour. The saves agree in every case looked at: the byte of a file is the
last file's, or whether the last file's map had every neighbour explored. The
port keeps it since protocol 126 (`Empire::may_settle`, read from the
save's); before, it asked the map as it stood and its first colony ships left
a turn early.

So for its first eight turns an empire's military sends no colony ship,
its own or a person's with the Colonization policy on (below), until
every star next door has been explored. The capital still queues its
colony ships on turn 1; they wait at home.

**The Colonization policy (pass 161).** The game object (`[0x9d9148]`,
`0x50` bytes, made by `0x4abef0`) keeps a byte at `+0x48`, 0 in a new
game. Two things write it: the no-sync save data's last byte
([`save-files.md`](save-files.md)) and empire order 80 (`0x50` in the
order handler `0x674c30`), which stores its value only when the empire
is the local player. The empire screen's Colonization panel sends the
order ([`ui-layouts.md`](ui-layouts.md)). It is one byte for each
machine, outside the turn's state. What it gates, for a person (player
type 2):

| Where | With the policy off | With it on |
|---|---|---|
| `0x626900` | `0x6272e0` (colony ships in a system) is skipped | runs, when the empire may settle |
| `0x6274c0` | only the player's own target list is used | the AI's list is drawn from too, when the empire may settle |
| sector admiral slot 9 (`0x659e40`) | `0x659eb0` is skipped | runs; of it, scouts (`0x65a0b0`) are still for computers only, and `0x65b200` re-aims colony task forces |
| `0x639770` | the local person is told `ColonyShipBlocked` | not told |

`0x49aef0` reads it too, only to decide whether a count (`+0x6c`) is
kept. So the policy hands a person's colony ships to the AI and nothing else:
it never scouts for them.

**New colony task forces** (`0x6274c0`). For a computer empire (or a
person with targets of their own, or with the Colonization policy on),
while the empire has free colony ships (empire slot `0x3ac`: ships with
colony pods, `0x462300`):

1. A ship is taken, by star.
2. Its target is the player's list first (`0x625a70`), else a draw from
   the AI's list (`0x6248f0`, below).
3. A route is read from a tree of the cheapest ways out of the empire's
   systems (`0x6d3c50` once, then `0x6d3d30`), a task force is made for
   the ship (`0x5a27c0`, `0x5a27d0`), given order 73 (mission 1, settle
   that planet) and the route (`0x49dea0`). `ColonyTFChristened` is shown
   to the local player.
4. Order 34 marks the request taken.

**The draw** (`0x6248f0`). Over the AI's list, last to first: a free
request whose planet exists and is not owned (a planet "owned" by `0x20`,
a guardian, only when slot `0x274` says it is gone), that is not on the
player's list, in a system where no other empire, unless a full ally
(`0x5be280` test `0x17`), has both a planet (system slot 75) and system
ships (slots `0x15c`, `0x14c`), with a route from the
tree, goes into a weighted list with its worth to the ship's colonists
(`0x63c3c0`: planet slot `0x264`). Those are the people aboard (`0x4622c0`),
who need not be the empire's own: the region limits, food, minerals, gravity
and climate class are theirs, and a region with other people than them is
not free. The empire gives its technologies, its `TFormRin` and what it sees
around the system. Every step that picks a planet for a colony ship asks this
way (`0x6272e0`, `0x626ad0`, `0x626fa0`, `0x6274c0`, `0x65b200`). The list is the plain kind
(`0x420090(0)`: weights as they are, and only entries of at least half the
largest weight, rounded up, take part); one entry is drawn from the game
stream.

**A planet's worth** (planet slot `0x264`, `0x6a81e0`, mode 0). 0 unless
the empire's scan is at least a surface view and the planet has no owner
and some region is free (nobody's or the empire's own, and empty or with
its own people). The base is planet slot `0x260` (`0x6a80f0`): the
sum of each region's value (region slot `0xfc`, `0x6c1ea0`)

    (2L / 3)² + (300 × MaxGrowthRate[fertility] − 2)² + (F + 1)² + M²

(`L` the region's population limit for the race, `F` and `M` the food
and minerals a full farm and mine would give, `0x66b0c0` and `0x66e080`),
times the square of the planet's gravity efficiency (`0x6692e0`). For a
computer empire it is then weighed by what the empire sees around the
system (star slot `0xa8`, `0x6d5f20`), a factor `f` starting at 1:

* 0 when none of its colonies is within 9 steps through systems it has
  explored, with no other empire's colony on the way (star slot `0xb4`,
  from each neighbour; the system itself does not count);
* × 0.6 when another empire has a colony in a neighbouring system, explored
  or not. One it has not explored counts only when the empire is in contact
  with the empire whose number is the colony's place in that system's list
  (`0x5bdf80` is given the place, not the owner: an original bug; version 1.3
  asks about the owner);
* × 2 for each of: its people on the planet (above 0.25, or 0.1 where it
  has its outpost there: planet slot `0x254`, `0x6ad7d0`), another
  empire's people there likewise, both, and natives of at least 1;
* with a colony of its own in the system: × 1.5 when another empire has a
  colony there too, else × 1.2 with another's outpost, else × 0.8;
* otherwise × 0.5 with another's outpost there, × 0.3 with another's
  colony, × 0.9 when the star is inside it: every lane and wormhole from the
  star is known to it and enclosed by its systems (star slot `0x94`,
  `0x6d5740`; lane `+0x08` and `+0x10`), else × 0.5 and a walk along every path of up to 9 steps out
  (star slots `0xb0` and `0xb8`, only into directions that are explored
  and end at its colonies): × 0.3 for each other empire's colony met and
  × 0.6 for each outpost, or with none, × (1 + 0.25 × empty systems + 0.5
  × its colonies at border stars + its colonies at interior stars + 1 if
  its capital was met). The walk counts a system once per path.

The report goes by empires, not planets (row 9.49): a star keeps one
object for each empire there (`tSystemImp`), which is a colony when it has
a planet (byte slot `0x12c`, the planet count) and otherwise an outpost
when it has regions on planets nobody owns (`0x138`). So each count above
goes up once an empire and system however many planets it has there, and a
full ally's (`0x5be280` test `0x17`) are left out. The port's
`settling::present`.

Until network protocol 122 the port asked only that the lanes were known, so
nearly every star in reach counted as inside and the walk hardly ever ran. Of
the picks of a lone free colony ship in the original's 13 games with 8
computers, 58 of 532 fell below half of the port's largest worth, which the
draw never takes; with the enclosed lanes 28 of 538 do
([plan](../plans/planets-from-turn-100.md)). The planets on the original's own
list of wanted planets (military `targets`) are those the port weighs.

The base is divided by 4 when the planet's climate class for the race,
less the empire's `TFormRin` level (empire slot `0x358`), is 4 or 5, and
by 8 when higher. The worth is the base × `f²`, rounded up.

**In the port** (`crates/moo3-sim/src/settling.rs`, `ai.rs`). Each turn,
each idle task force of a computer empire with colony pods, in id order,
draws a target from the unowned planets the empire has a surface scan of,
by star then orbit, and is ordered there (`AddWaypoint`, `Colonize`).
Differences:

* Each free colony ship is made a task force and sent the same turn
  (`FormColonyTaskForce`), as the original does (row 9.4); outpost ships and
  the player's lists are left out. The original's request also stays taken while
  a colony ship in the system is bound for the planet, which the port does
  not read from a save.
* The list is rebuilt each turn in star and orbit order; the original's
  order is the order planets were scanned, with holes refilled.
* The route is the cheapest way along the lanes and wormholes the empire
  knows (plan 9.63, "Routes keep to the lanes" below), from the task
  force's star; the original's tree starts from the empire's systems.
* A star's links are its lanes and wormholes: the walks (`0x6d5f20`,
  `0x6d6370`, `0x6d67a0`) skip a link whose slot 15 says off-road.
* Not read: a planet's own ships or guardians.
* The draw uses the empire's AI stream.
* A computer empire learns of planets through its scouts (below).

## Routes keep to the lanes (plan 9.63)

The route tree (`0x6d3520`, called by `0x6d3c50`, `0x6d3b40`, `0x6d3ec0`)
grows from its first stars by the cheapest travel cost, each link at its slot
19 (a lane's length, 1 for a wormhole). Its flags:

| Flag | Effect |
|---|---|
| 1 | do not stop at the target: reach every star |
| 2 | go on only from a star the empire may pass (`0x6d33f0`, below), or the first one |
| 4 | use a lane the empire does not know |
| 8 | skip off-road links (`0x6d2e70`, link slot 15), and add no straight way |
| 0x20 | add no straight way from the first stars |

| Caller | Flags |
|---|---|
| Colony ships `0x6274c0`, outposts `0x627e30`, scouts `0x65a0b0` | `0x1b`, `0x19` |
| Build step `0x6297a0`, deployment `0x62d5d0`, attack `0x630560` | `0xb` |
| Defence `0x62f990` | 3 |
| New Orions' strike `0x638630` (`0x6d3f40`, "mode 4", plan 9.45) | 4 |
| A person's task force (`0x44d48f`, then `0x44d4d1`) | `0xa`, then 0 when there is no such way |

**Stars it may pass (`0x6d33f0`, row 9.4).** A way goes on from a star
where the empire has a system object (`tSystemImp`). It goes on from any
other only when the empire has explored it and has a treaty in force
(`0x5be1d0`) with everyone who has one there, the Guardian included: war,
plain neutrality and no contact all block. Any star may still be where a way
ends. Port: `settling::Map::passes`.

An empire's system object lists its planets there and its regions on planets
nobody owns (`+0x6c`, saved as `System.references`), and goes when both lists
are empty. When such a planet gets an owner (`0x69c8b0`, at `0x69ce80`),
`0x693c90` first makes every region the new owner's, and only then the loop at
`0x69d230` takes each region off the list of whoever holds it: the new
owner's. **Another empire's people settled over stay on their empire's list
for good**, so that empire goes on passing the star, whoever holds it and
whatever the treaties, and still counts as being there. On the turn-200 save
the KLACKON pass Keoan, held by an empire they are at war with, because their
people on Keoan VIII were settled over. In all five planets of the autosaves
settled over while others still lived there the entries stayed (turns 72, 79
twice, 81 and 199). Port: `system::OldClaim`, read from a save's references
and kept by `StarSystem::settle_claims`
([original-bugs.md](../original-bugs.md), 167). Version 1.3 keeps none (plan row
10.31).

**A person's way (`0x44d290`).** The flags are 10, then 0 when that way costs
nothing (there is none). The first star gets no exemption in the tree
(`0x6d2e70`, `0x6d3150`), so from a star the empire may not pass there is only
the second try. Flags 0 let any star be passed, but an unknown lane costs the
off-road price (`0x6d2de0`, 20 times), as does leaving the lanes, and the last
leg may be straight from any star reached (`0x6d32a0`). Port: `travel::path`,
`way_any`.

So only defence, the strike and a person's second try may leave the lanes, at
20 times the cost. In 70 turns of the original's autosaves no task force does.
The port (`settling::links`, `route`, `any_route`) keeps every computer's way
to the lanes; the strike leaves them only when no lane leads there. Defence
does not: such a trip would nearly always be past the turns it allows. Two
differences are left in the computers' ways: the port lets a way begin at a
star the empire may not pass, and leaves out unknown lanes where the original
charges the off-road price.

## Settling an empire's own systems (pass 181)

A **system colony ship** (a `Systship` design with colony pods, such as
the shipped `SystemColony`) never leaves the system where it was built. It
settles another planet there.

- **Built** by a colony's local defence step: "Local defence" below, step 5.
- **Sent** by `0x6272e0`, in the military's step before the colony task
  forces (`0x626900`, when the empire may settle). For each star with an
  open request, each of the empire's system colony ships there, from the
  last, that is not sent yet draws one of that star's requests (`0x6248f0`
  with the star). The worths are those of "Settling new planets", and the
  same star is passed over while another empire has a planet and system
  ships there, unless it is a full ally (`0x5be280`, test `0x17`): that is
  the draw's own test, so it holds for task forces too
  (`colonize::closed`, row 9.72). A request that is
  drawn is taken. With none left the star is done.
- **The order** is `0x41` (system slots 126 and 128): the ship's slot, its
  planet, and whether to set or clear it. The system keeps them in a map at
  `+0x12c`.
- **Landed** by `0x6dc090`, at the end of the system's own economy step
  (slot 44). Nothing happens, and the orders stand, while another empire's
  task force or system ships are there and no treaty covers them. Otherwise
  each ship in the map lands as a task force's does (`0x4627c0`, or
  `0x462bc0` with outpost pods), and then the map is emptied, whether they
  landed or not.

**In the port**: `Ship::settle`, `Command::SettleInSystem`,
`colonize::land_system_ships` (after the task forces' landings), and the
start of `ai::settle`. As for task forces, every other empire's ships count
as in the way, because the treaty test is not ported. A person sends
one as in the original, by listing the planet (SEND COLONY, SEND OUTPOST). Orders still in the map of an original save are not brought in,
so a ship that waits there for others' ships to leave draws again. Of 1,786
planets a lone system colony ship drew in the original's games, 12 fall below
half of the port's largest worth, as if the best planet were not on the list
([plan](../plans/planets-more-games.md)); why was not found.

## Scouting (the sector admirals, pass 65)

Each sector has a `tAISectorAdmiral` (vtable `0x924000`; the military's
`+0x34` list). Its slot 9 (`0x659e40`, the gathering step; the New Orions
take `0x65b7d0`) runs `0x659eb0`: the sector's task forces are split by
the kind of their order 73 (task force `+0x20`): kind 0 (explore) go to
`0x65a0b0`, kind 1 (settle) to `0x65b200`. Slot 10 does nothing.

The New Orions have neither: `0x659e40` runs `0x65b7d0` for slot 0 and returns, and
the military (`0x6242e0`) skips the settling step `0x626900` for it. The port sent
their warships exploring until network protocol 117 (`PastRules::orions_explore`).

**`0x65b200`.** For each settling task force not on a lane. One short of its
star with no route gets a route there. At its star, by how often it has tried
to land (`+0x6c`, which `0x49aef0` counts for a computer empire, and for a
person with the Colonization policy on):

* twice or more: disbanded (order 79), and a person is told
  `ColonyTFDisbanded`;
* with no colony ship left: disbanded, unless it is a person's;
* once: order 73 for another planet of the same star, drawn by worth (planet
  slot `0x264` in mode 1: as for a new one, but the climate and the reach of
  the empire's colonies do not count), or disbanded when none is worth
  anything;
* never: it waits (another empire may be keeping it away).

In the port `ai::settle` and `TaskForce::landings`. A person's ministry
weighs every planet by its base value alone: `0x6a81e0` looks at the
situation only for computer empires.

**`0x65a0b0`.** The targets are the stars in empire slot `0x364`
(`0x67dc60`): the set of unexplored stars at the ends of lanes the empire
knows (star slot 39 adds them; see [`fog-of-war.md`](fog-of-war.md)). With
none, every scout gets order 79 with 1 (disband, `0x49c1a0`; see "Disbanding task forces"). A
sector keeps at most four scouts under way: scouts still heading for an
unexplored star count against the four and are left alone; scouts whose
target is explored are free to go again.

Two route trees start from the stars of the empire's colonies
(`0x2d8`, `0x6d3c50` with flags `0x1b` and `0x19`), one from the
systems in empire slot `0x334` (for new scouts), and one from each free
scout (`0x6d3b40`). Then, while there is room and a scout (or a new one
can be made):

1. Every target star still unexplored, with a way from the colonies, and
   with no colony of another empire there (a guardian's, or a known
   empire's not at peace, `0x5bdf80`, `0x5be1d0`), is weighed: `30 − 5 ×`
   the stars on the way from the colonies (both ends counted), or 5 when
   that is below 10; plus a bonus for the steps `h` from the nearest free
   scout (or from the new-scout tree): 45, 30, 20 for 1 to 3, `18 − 2(h −
   3)` for 4 to 8, `6 − (h − 8)` for 9 to 13. A star a scout is already
   at is left out. Stars explored meanwhile leave the set (`0x36c`).
2. The list is the squared kind with a floor of 0.2 × the average
   (`"0.2"`, `"0"` at `0x923f80`); one (star, scout) pair is drawn from
   the game stream.
3. A new scout is made from a free ship where the way starts
   (`0x659fd0`); if none, no more are tried. A drawn scout that is more
   than one step further from the star than the colonies are gets order
   79 instead; otherwise it gets order 73 (kind 0, explore that star) and
   the route (`0x49dea0`), and the star leaves the set.

Free scouts not drawn get order 79.

**The target set (row 9.4).** The empire's set (`+0x2e8`, slot `0x364`)
holds the unexplored stars across a lane or wormhole, not an off-road
link, from a star it has explored. A star leaves it when a scout is sent
there (`0x36c`) and comes back when that scout's order ends (`0x49bfa0`
case 0). In 11 saves the set worked out this way, less the targets of the
scouts under way, is the saved one except for a few stale stars. A target
is passed over when a colony of the Guardian's is there, or one of an
empire it has met with no treaty; an empire it has not met does not count.

**In the port** (`ai.rs`, `scout`). The empire is one sector, and its
scouts are the task forces with an explore order (kind 0). New ones come
from the reserve and go out the same turn; idle ones are disbanded. The
targets are worked out from the lanes and wormholes each turn, as above (from the
lanes alone until network protocol 117, `PastRules::wormholes_unscouted`; a scout sent
through a wormhole comes out the same turn). The draw uses
the empire's AI stream.

## Ordering ships and troops (the military ministry, pass 66)

The military's slot 10 ends with `0x6297a0`, which orders what the
empire's colonies build in their ship queues (planet slot `0x46c`). The
planet governor never touches that queue.

**The counts.** Empire slot 112 (`0x679470`, after slot 111 clears them)
counts the reserve: the empire's free ships (its `+0x29c` list), by the
design's ship mission (`+0x48`), ready (`0x1f8`: `+0x498`, `+0x4c8`) or
not yet (`0x1fc`: `+0x4a8`, `+0x4f0`); and its pool of ground units by
type (`0x1c8`, `0x1cc`). Each sector then counts its deployed ships
(slot `0x204`: `+0x484`, `+0x540`), and the starships and ground units
already in its planets' military queues into a third set (`0x200`:
`+0x4b8`, `+0x518`; troops `0x1d0`: `+0x3d0`, `+0x458`), to which each
pick then adds. Only starships are in those lists; system ships and
orbitals belong to their systems and planets.

**How many.** Every colony with fewer than three items in that queue
(for a person only those with slot `0x3c4`, the viceroy switch, set and
`0x478`, the ship queue's `+0x18` byte, clear; see
[`planet-governor.md`](planet-governor.md), "The viceroy switch")
asks for the difference, after a local-defence step (`0x629fd0`, below).
Before that, on turn 1 (the game's turn counter, `[0x9d8d94] + 0xa`, is
1) every empire but the New Orions (slot 1 to 31) fills its capital's
queue (empire slot `0x154`) to two items with colony ships: the design
`0x62b400(8, 2)` (no size range for mission 8, so the last one), one
order 61 for each free place, given as the place. When the design is not
in the capital's list for that queue (`0x666650`), the capital orders a
shipyard module instead (planet slot 206, `0x695f30`). There is no check
of the player type, so a person's capital gets them too. (Pass 153 read
this as single-player only; it is not.) The port does this in
`ai.rs` `first_colony_ships` (pass 154).

The New Orions run this step too (pass 132): only the colony ship and
transport weights leave them out. In autosaves 6 to 10 their capital's
ship queue fills with warships (missions 0, 4 and 5, hulls 8 and 9);
the port had them order nothing.

**The draw** (`0x62a360`). A plain weighted list (its "squared" byte,
`+0x28`, is set and then cleared again; floor 0.2 × the average, `"0.2"`,
`"0"` at `0x92254d`) gets four categories; the drawn
one is removed (`0x420760(1)`) and the draw repeats when it yields
nothing. `u(r)` is `MilitaryAI.txt` `UrgencyToFillReserves` for the
first of 10%, 20%, ..., 100%, 120%, 150% that `100r` is under, else the
last (`0x686660`); `B` is `BuildItemBalance`.

| Key | What | Weight |
|---|---|---|
| 5 | Ground units (`0x62ce00`) | `u(troops / 40n) × 100 × B` (grunts), `n` one more than the empires its border policy (`0x5be080`) is 2 or 3 towards |
| 0 | Colony ships (`0x62ca00`, not the New Orions) | `(11 − colony ships ready, not ready, picked, deployed) × 100 × B`, at least 0 |
| 1 | Transports (`0x62cc60`, not the New Orions) | `r` = troop room (empire slot `0x78`: the task forces', `0x6c31b0`, the free ships', `0x673e20`, and that of the ships in its planets' queues, `0x6a93a0`) over `max(4 × troops / 5, 1)`; `u(r)` when `r < 1`, else 0; less 1 when above 1; `× 100 × B` |
| 2 | Warships (`0x62cad0`) | `w = ceil(deployed × ReserveSize(level) / 100)`; `u(reserve and picks / w)` (9999 when `w` is 0), at least `level + 2`; `× 100 × B × 2` |

`level` is the empire's war footing (`+0x14c`, set by setting order 0;
0 is peace and prosperity), and `ReserveSize` the `unrest.txt`
`EconUnrest` row (`0x686630`, "the desired ratio of reserves : deployed
forces").

* **Colony ships** take a starship design of mission 8 (`0x62b400(8,
  2)`), **transports** mission 7.
* **Warships** (`0x62bb80`): each mission 0 to 6 gets `ceil((want − has)
  × 10 + 2)` when above 0 (a list with squared weights), `has` being its share of the reserve and the
  picks, `want` its `ShipRatios` share among the missions the empire has
  a starship design for (empire slot `0x55c`; a seventh each when none
  has a ratio). One is drawn (removed if no design comes of it); mission
  0 tries a planet destroyer (2) first.
* **Ground units**: the next troop type ([`ground-combat.md`](ground-combat.md),
  `0x62c3b0`).

A design for a mission (`0x62b400`): from the largest hull the empire can
build (empire slot `0x384`: 4 plus its `_BldHull` technologies) a size is
drawn evenly from a range (`0x62b550`): missions 0, 3, 4 from
`ceil(2m/3) + 1` to `m`; 1, 5, 6 from `ceil(m/2)` to `m`; 2 just `m`; 7
from `ceil(m/4)` to `ceil(m/2)`. The design (`0x67d1c0`) is, looking from
the last, the first of that mission, hull kind and size; else the largest
smaller one; else the smallest larger one.

**Placing them.** The colonies are put in order of industry (planet slot
`0x2d4`, most first), and the items in order of cost, the cheapest first
and equal ones as picked (a tree by cost, `0x63b4d0`). Each colony, while
it has a free place (at most three tries), takes the first item it can
build (`0x629e90`: in its buildable list, so a design whose hull fits the
planet's `_BldHull` plus 4). The first half of the colonies take any item;
the others only an item whose cost over the points their military queue
gets (slots `0x2fc` and `0x310`, from the money planned for category 1) is
under 11. That money is bounded by what the queue still needs, so a poorer
colony with an empty queue takes nothing. The dear items, colony ships
above all, are therefore often left over. A ship too large for the planet
is taken all the same while the empire's largest hull is above the planet's limit: the planet orders a shipyard
module in its place (slot 206, below) and the ship is given up. Items
nobody takes are dropped.

**Local defence** (`0x629fd0`, pass 152): before the count, each colony
may queue an orbital or system ship, a planetary defence, a deployment
centre or a system colony ship; see "Local defence" below.

The largest hull (`0x6765f0`, cached at `+0xcf4`) is 4 plus every `+`
`Hull_Bld` value above 0 (rounded) of the technologies the empire knows
(`0x55bfe0(empire, 5, 3)`); they are the planetary modules of
`TechTables.txt` (Basic Systems Module and on). A planet's own limit
(planet slot `0x334`, `0x695eb0`) is 4 plus its `Hull_Bld` modifiers,
from the modules it has built. Without the two starting modules no
colony ship (hull 5, size 6) can be built.

**In the port** (`building.rs`, `ai.rs` `ships`). The four weights, the
design picks and the placing are ported, and since plan 9.3 (2026-12-23)
each colony's own hull limit with the shipyard modules. In the original's
saves of turns 30 to 100, 1,417 of the 1,449 ships queued fit their
planet's limit. Since plan 9.4 (2026-12-23) the counts, the plain draw,
the order by cost and the poorer colonies' points are the original's too:
one turn from each of the saves of turns 30 to 59 and 70 to 99 adds 607
and 1,310 items to the queues against 625 and 1,357 (before: 820 and
1,995), and each step sees the queues with the earlier steps' orders in
them, so none passes three items (in the original's saves none does).
Differences: every free ship counts as ready, which only the per-list
split shows; the draws use the AI stream. Missions without a
hull range (colony ships, 8) take the last design of the mission, as the
original's size −1 does.

**A loaded save shows these orders at once.** A person's build step runs as
the turn opens, so a planet whose military queue holds fewer than three
entries in the save shows entries the save does not have, and other ones in
the port than in the original (Voross V on the KLACKON turn-200 save, where
the queue is empty). Over 82 pairs of saves a turn apart the port adds as many
as the original; see `docs/plans/voross-build-queue.md`.

## Local defence (the military, pass 152)

Before the ship-ordering draw (`0x6297a0`, above), each colony whose ship
queue (planet slot 283, `0x697f10`) holds fewer than three items runs
`0x629fd0` once. The colonies go in order of their defence (planet slot
305, `0x6a90c0`, most first): the sum of planet slots 59, 56 and 61 (the
bases, shields and orbital ships that the New Orions' strike also counts,
"The New Orions' punishment" below), cached for the turn. Each colony is
given its place in that order over the number of colonies (`r`, 0 for the
first; ties by the order the empire came to have the systems, so of the
colonies with no defence the newest are the last) and a table of shortest paths from the systems the empire gathers
its fleets at (empire slot 205, `0x67c810`: its capital's and those with
a deployment centre, see "Defending colonies"; built by `0x6d3c50` up to
11 steps).

**The two star lists.** An empire keeps two sets of stars where it has a
system with planets (empire `+0x37c`, read by slot 191 `0x62a350`, and
`+0x36c`, slot 188 `0x62a340`). They follow its lanes' flags, kept as
systems are gained and lost (star slots 38 to 50, `0x6d5860` to
`0x6d6e50`, a walk of up to 10 lanes from the system's star; the same
walk as `0xb4` in the colony-ship worth above):

* A lane is *enclosed* for the empire when every way on from it, without
  going back along a lane or through a star already on the way, reaches
  one of the empire's systems, a dead end or a star on the way within 9
  more lanes (star slot 44, `0x6d6370`). The lane's `+0x10` bit (lane
  slot 8) marks an enclosed lane, and `+0x14` (slot 11) one where no other
  empire's system was met on the way (slot 44's second result). Lanes
  already marked are not walked again. Off-road links never count (lane
  slot 15).
* A star is in the **border** set (`+0x37c`, star slot 35 `0x6d5620`) when
  one of its lanes is unknown to the empire (lane slot 4: neither end
  explored) or not enclosed.
* A star is in the **threatened** set (`+0x36c`, star slot 36
  `0x6d56b0`) when one of its lanes is unknown or not enclosed without
  meeting another empire. Every border star is threatened.

#### Border and threatened stars

The marks and the sets are kept and change only at these times
(`moo3_sim::frontier`):

* **An empire gets its first planet at a star** (system slot 74, star slot
  38 `0x6d5860`; the function that makes a new game's homes, `0x4062d0`,
  ends with the same call for each, one empire after another
  (`frontier::new_homes`; the port left it out until network protocol 115,
  see "Homes" below); only an empire that breaks away in a running game
  gets its capital without it). Every other empire within the
  walk's reach has the `+0x14` bit taken off its lanes around its system,
  along the way the walk came, as far as its own systems and stars it has
  not explored (slot 39 `0x6d5a40`, and slot 47 `0x6d5be0` past a star the
  newcomer has not explored). Its system there joins its threatened stars.
  Then each of the newcomer's lanes is walked and marked: slot 49
  (`0x6d6c70`) sets both bits on all lanes out to its systems when no
  other empire was met, slot 50 (`0x6d6e50`) the `+0x10` bit when one was,
  and adds the others' systems on the way to `+0x38c`. Last the star joins
  the two sets by the rules above.
* **An empire explores a star** (the end of star slot 52, `0x6d7070`) **or
  loses its last planet at one** (system slot 6 `0x6d9df0`, star slot 41).
  Its systems that lanes without the `+0x14` bit lead to from there have
  those lanes walked and marked again (slot 40 `0x6d5d80`, slot 48
  `0x6d69d0`), and leave a set when its rule no longer holds.

So a star can stay in a set, or out of it, after its rule changed. The
port worked the sets out from the lanes each time until 2026-12-24 and
missed 73 of 180 threatened stars in the saves of turns 30, 60, 85 and
99. With the marks read from the saves and kept, one turn played from
eight saves gives the next save's sets exactly (348 threatened and 202
border stars).

**Homes.** In every one of the original's turn 1 saves looked at, each
empire's home is in both sets. As computers attack only stars in the *target's*
threatened set (slot 188), leaving the homes out of a new game made every home
star safe, and those behind it too, since a way never passes a star of an
empire without a treaty: at turn 141 of a game with 8 computers no home was in
either set, and three of its wars had no target within reach at all. The gap
hid from the save comparisons, as a loaded save brings its sets with it.

**The chance.** `MilitaryAI.txt` `LocalDefensePriority` gives `base`
(5), `border` (10), `threatened` (10), `home system` (5) and `min systems`
(10) (`0x686970`). For each free place (the loop runs until the queue
count, counted up once per try, passes 2):

1. `L` = base, + border if the colony's star is a border star, +
   threatened if it is threatened, + home system if the colony is in the
   capital's system (planet slot 301, `0x6a62c0`). With fewer systems
   (systems with planets, empire slot 83's list) than `min systems`, `L`
   becomes `L × systems / min systems` (integer division).
2. A roll `[0, 100)` of the AI stream (`0x9d8ec8`)
   under `L` tries a **system defence** (`0x62a880`, below). That ends the
   try when it queues something.
3. Otherwise, for the system's main planet (system `+0x1c`) outside the
   capital's system (system slot 27, `0x6db980`):
   `DeploymentCenterPriority` (`base` -7, `per jump` 10, `border` 2.0,
   `cap` 10, `0x686a00`; the file says 5 and 40, but the game looks for the
   four in one column where the file has them in one row, and takes its own
   figures for the last three,
   [`original-bugs.md`](../original-bugs.md), row 228) gives `D = base + per jump × jumps`, the jumps
   being the length of the path to the star from the nearest system it
   gathers its fleets at (0 without one, `0x6d3d30`; pass 159: the port
   measured from the capital alone until then, so a centre nearby did not
   lower the chance of another); on a border star `D = round(D ×
   border)`; at most `cap`.
   A roll under `D` tries a **deployment centre** (`0x62b000`, below).
   That ends the try when it queues one.
4. When the star is threatened and `r` is above 0.8 (the least defended
   fifth), a system defence is tried, then, when `D` was above 0, a
   deployment centre again.
5. If neither of those queued anything (or step 4 did not apply), and the
   planets at the star that a system colony ship could take (system slot
   132, `0x6dbfe0`: planet slot 153 `0x6a81e0` worth at least 1 for kind
   1, or targeted by the military, `0x625240`) outnumber the empire's
   system colony ships there and in its planets' queues (system slot 131,
   `0x6dbea0(1)`), a roll under `SystemColonyShipPriority` (5,
   `0x686a40`) queues a **system colony ship** (`0x62b090`): design
   `0x62b400(8, 1)`, mission 8 and the system hull kind.

**A system defence** (`0x62a880`) needs a queue of 2 or fewer holding at
most one item of class 6 (`0x62b2d0`: an orbital ship, or a system
ship that carries no colony or outpost pod; also an item that is no ship
when `0x58d7d0` gives 11 for it). Starships are class 0 (colony or
outpost ships), 1 (transports) or 2, system colony ships 0, and a ship
with no design 9. With `n` the colony's planets in the system (system slot 75) and
`s` the system's ships (system slot 62, `0x6dadb0`), the
`PlanetaryDefensePriority` row (`0x6869b0`) is `only planet` (base 50,
multiplier 1.5, cap 95) when `n` is 1, `best planet` (30, 2.0, 95) when no
other planet of the empire in the system has a greater defence
(`0x632470`: the planet slots above, × `0x631f30` for another owner),
else `other` (70, 1.0, 95). `P = min(round(multiplier × s) + base, cap)`.

1. A roll under `P` tries, in order:
   * a **planetary defence** building (planet slot 209, `0x696de0`, below);
   * when the planet's orbital ships (slot 157, `0x6ac5e0`, its `+0x194`
     ships) are fewer than its room for them (slot 158, `0x6ac620`: 3 ×
     its moons + 3), an **orbital ship**: a mission is drawn evenly from
     0, 1, 3 and 4 (`0x62b670`, the 0.2-floor lottery; 0 means the
     planet destroyer mission, 2) and the design is the orbital of that
     mission nearest the planet's hull limit (empire slot 253, `0x3f4`,
     kind 0, size = planet slot 205). A design larger than the planet's
     limit queues a shipyard module instead (planet slot 206, `0x695f30`,
     below); one the planet can build is queued (order 61, `0x6669f0`).
     No design ("c" = 99 as its size) queues nothing.
2. When `s` is above 10 (`0x9055d0`), a roll under `min((s - 10) × 5,
   95)` stops here with nothing queued.
3. A **system ship**: `0x62b850` (a plain weighted list) counts the system's ships by mission
   (`+0x48` of each design, missions 0 to 9). With `c` = missions 0, 1, 3
   and 4 and `t = c +` missions 5 and 6 `+ 1`, the lottery holds missions
   0, 1, 3 and 4 at `1000 - 1000 × count / t`, 5 the same when `c` is above
   5, and 6 at `1000 - 1000 × count / 2t` when `c` is above 10. **The
   weights are passed as bytes** (`MOV DL,0xe8; SUB DL,AL; MOVZX`), so each
   is that value modulo 256 (1000 becomes 232; a weight of 0 is left out):
   see [original bugs](../original-bugs.md). Drawn missions are removed
   and the draw repeats until a design comes: `0x62b400(m, 1)` (mission 0
   tries 2 first). The design goes through the same hull check and order
   as an orbital.

**A deployment centre** (`0x62b000`) needs a queue of 2 or fewer holding
at most one item of class 6; planet slot 208 (`0x696c30`) then queues the
`MoblCent` building when it is in the planet's list for the military
queue (`0x666020` on colony `+0x18`).

**Where they go.** Every local-defence item, ships and buildings alike,
goes to the military queue (colony `+0x18`, the one security buildings
use) through order 61 (`0x6669f0` for ships, `0x6667e0` for buildings).
The order's byte (`+0x38`, command slot 17) is the place to insert at
(`0x667300` walks that many items and refuses more than 2); the AI passes
the queue's length, so items go at the end.

**A planetary defence** (planet slot 209, `0x696de0`) takes the planet's
list for the military queue and keeps the buildings with a ` PlanDef`
value (the empire's known technologies with that value, `0x559f20`), and
of those the ones that also have `PlanShld`. One of the shield buildings
is drawn evenly (the stream it is given, the main one here). Each
candidate without an ` Achieve` tag is checked against six base codes
(`ShipYard`, `FireBase`, ` MisBase`, `SpcSupFB`, ` ReconFB`, `AnFlotFB`,
from `0x929eb8`; two more slots are empty). Per code it keeps the
building whose ` PlanDef` value is largest (`0x6f4170`, at least the
kept one's, so the later on a tie), and likewise for buildings with no
code. The planet's count of each code (slot 373, `0x5d4`) then picks:

1. a code it has none of with the highest value was meant to come first,
   but its search starts from -1 made by `0x6f4960`, which reads it as
   4,294,967,295, so it never finds one ([original
   bug](../original-bugs.md) 155);
2. the drawn shield;
3. else the building with no code, when its value is at least that of
   step 4;
4. else the building of the code it has none of with the highest value.

With no candidates at all, the drawn shield is taken. In the game's data
the candidates are `BeamBase` (`FireBase`, 5), `MisBase1` (` MisBase`,
3), `SpaceBas` (`SpcSupFB`, 7) and `PlnShd01` (no code, 3). No building
has `PlanShld`.

**A shipyard module** (planet slot 206, `0x695f30`): when the empire's
largest hull (slot 225) is above the planet's limit, the cheapest
(`Cost` value) building with a `+` `Hull_Bld` value above 0 that the
planet can build and does not have is queued. With none buildable it
still reports success. These are security buildings too (`BscSysMd`,
`AutoAssm`, `SpaceDck` and the other modules).

**In the port** (`local_defence.rs`, called first in `ai.rs` `ships`).
Pass 152 ported the border and threatened sets, the chance, and the
system defence's orbital and system ships. Pass 153 added the planetary
defence building and the deployment centre, both ordered with
`BuildBuilding` into the military queue.

**How often system colony ships come.** From one turn-2 save, END TURN
only, the original finished a `SystemColony` ship on turn 27 and the port
none by turn 51. The order was not the cause: over 70 pairs of autosaves
the original ordered one for 80 of 5,337 free places (1.50%), and the port
76 of 4,778 (1.59%). The queues were too slow, as the military grants were
paid and never spent ([`economy-turn.md`](economy-turn.md), "Military
grants"). The person's empire from that save, same seeds before and after:

| | Before | After |
|---|---|---|
| Games with one by turn 27 (of 300) | 1 | 20 |
| Games with one by turn 30 (of 300) | 24 | 45 |
| Games with one by turn 51 (of 50) | 16 | 28 |
| First colony ship by turn 13 (of 300) | 9 | 233 |
| Second colony ship by turn 19 (of 300) | 9 | 204 |

The original's own run had colony ships on turns 13 and 19. One on turn 27
is now an uncommon draw, not a missing rule.

Pass 181 added the system colony ship (`Ctx::system_colony_ship`), and
plan 9.3 the shipyard module (`shipyard_module`). An order for a module
the planet has already ordered this turn is dropped (no planet in the
saves has the same module queued twice, of 929 queued).

Differences from the original:

* With more than 20 colonies the original's sort (`0x639e80`) swaps ties
  about by a counter all sorts share; the port keeps them in order.
* The colonies' defence order leaves out their orbital ships, because the
  port keeps ships by star, not by planet. For the same reason, orbital
  and system ships are counted at the star.
* The military queue's list is the governor's filter with the order's own
  place check (`GameState::building_item`).
* The rolls use the AI stream.

## Border policy (the military, pass 71)

Every empire keeps a border policy towards each empire it has a record
with: the side's `+0x30` (`0x5be080` reads it, 4 without a record;
order 32 sets it, `0x5be0b0`). `MilitaryAI.txt` names the values: 0
quiet front, 1 defensive front, 2 total war; 3 is a holy war (its
`AdvantageNeeded` row), reached only by a computer empire at war. War
losses then lower the casus belli (`diplomacy.md`, "A holy war"). A new
record starts both sides at 1 (`0x5b5500`).

`0x6378a0`, in the AI's slot 9 after the territory's think, runs
`0x6378f0` for every other empire that exists, lowest id first:

1. No record: the policy is set to 4 if it is not already.
2. The stance (`0x5bdfb0`) is compared with the one the military noted
   (its `+0x1f0` table, -1 at the start, `0x623980`). If it differs, the
   stance is noted (order 31) and the policy starts from the stance's
   `DefaultBorderPolicy` (`0x686850`: 1, 0, 1, 2 for enforced peace,
   treaty, no treaty, war).
3. A person's empire just takes that policy, and may change it on the
   Victory screen (Rules of Engagement, `0x4616d0`) until the stance next
   changes. A computer empire draws
   from a squared list (the AI stream) of keep,
   raise and lower (`BorderPolicyModificationPref`, 8, 7, 3, `0x6868a0`):
   raising only up to the default and lowering only from it (-5000
   otherwise); under enforced peace a defensive front cannot rise and
   total war can only fall. Then by the policy, with `b` this empire's
   casus belli band against the other (`0x5bdfe0`):

| Policy | Raise | Lower |
|---|---|---|
| 0 | `+ 8 − b` | never |
| 1 | `+ 6 − b` | `+ b − 12` |
| 2 | `+ 2 − b` | `+ b − 10` |
| 3 | never | `+ b − 8` |

   Entries above 0 go in; the draw raises or lowers by one. The list is
   made with a floor of `"0.2"` of the average, but the function clears it
   to 0 before it draws (`0x637970`, assigned at `0x637ca0`), so the
   smallest chance counts too: a total war front without a war, casus belli
   band 8, relaxes 1 time in 65. The port kept the floor until network
   protocol 45, and such a front never relaxed. In the long game's saves that
   row relaxed 7 times in 320.
4. If the policy changed, order 32.

Every 16th turn a computer empire also refreshes its ship designs
(`0x637da0`, by the technologies it learned since, then empire slot
`0x110`); traced in [`ship-designer.md`](ship-designer.md) and ported
as the `Redesign` order (pass 83).

**In the port** (`military_ai.rs`, `ai.rs` `border_policies`, after the
planets' governors): exact for computer empires. The orders are
`NoteStance` (31) and `SetBorderPolicy` (32); the noted stance is kept on
the diplomacy side (`Side::seen_stance`) next to the policy
(`Side::border_policy`), so it is lost if the record is. A person's
empire takes the stance's default as the turn opens (`stance_policies`,
since protocol 125); until then its policy never followed the stance.

**Seen in the saves.** 20 games of the original with a person who gives no
orders (`MOO3_RE/idle121`): of 644 relations at war all 602 with the war noted have the
policy at 2; the other 42, still at 1, are the turn the war began, before the next
turn's orders. All 3,629 neutral ones with that noted are at 1, and 29 more are at 2 with
the war still noted, the turn it ended. In the test team's KLACKON game three wars were declared from
turn 202 on: each time the policy is 1 in the save of that turn and 2 in the next.

**What it does to a battle left to the computer.** A trade agreement alone
makes the stance 1 (treaty), though the two still fight when they meet
(`0x5be180`, [diplomacy.md](diplomacy.md)). So a person has a quiet front with
every partner, and the computer's mission for them is Defend Planet beside a planet of
their own, else Blockade Planet, never an assault; against a Defend Planet the battle
is called off and nothing is bombarded. In a war it is total war, and the
fleet assaults what it is strong enough for.

## Defending colonies (the military, pass 72)

The military's warship deployment (military slot 10, `0x62d5d0`) runs
once a turn for each computer empire. Pass 72 ports the defense of the
empire's own systems, pass 73 the attacks and pass 74 the troops sent
after them (see "Attacks" and "Troops for the attacks" below).

**Strength.** A task force's strength is the hull points of its ships
(design `+0x80`, `0x49e2d0`). A foreign task force's strength is scaled
by `0x631f30`. Take each empire's level: 1 plus its levels in the
`Energ`, `MthCm` and `Const` fields (`0x922210`), or 200 for the New
Orions and ids past 31. Let `v` be the other empire's level over this
one's. The factor is 1 when `v` is 1 or less, else `v - (v - 1) / 2`.

**The reserve** (empire `+0x4a0`) is the hull points of the empire's free
warships: ships of missions 0 to 6 in no task force. The port counts only
starships here, because system ships cannot leave their system.
**Deployed** (`+0x490`) is the same for ships in task forces. With
`total` the two together and `r` the war footing's `ReserveSize` over
100, the military keeps back `total - trunc(total / (1 + r))`.

**The gather** (`0x62e3b0`) fills maps keyed by star and then by arrival
turn.

* **Threats.** These come from every task force of every other empire
  that the military knows of (the military's `+0x54` lists, checked by
  `0x631dd0`), placed at the star its position names (`0x49cbf0`, the
  position's slot 5). For a task force between stars that is the star
  it is heading for (`tWarpLanePosition` slot 5, `0x4038a0`, returns
  `+8`), so one on its way to a system counts there already (7.4; once
  read as having no star). The scan only lists those it sees, so a task
  force far out on a long lane does not count yet ("What an empire sees"
  below). Under enforced peace, a task force counts once the peace has
  run out, if it is at a star where this empire has a system (`0x74`,
  `0x12c`). Under enforced peace with 1 to 3 turns left, it is only noted
  (`G`). With any other stance, it counts if the two fight when they
  meet (`0x5be180`) and it is at such a star. The port reads "a system
  of this empire" as a star with one of its planets.
* **Which task forces it looks at** (7.4). The gather takes both the
  threats and the empire's own task forces from the military's lists
  (`+0x50`, one `std::list` of task force references for each of the 32
  slots), not from every task force in the game. A task force goes on a
  list when the empire first sees it (`0x49e520`: the empire's bit in the
  task force's `+0x1c` mask was clear; it sets the bit and calls
  `0x631d80`). The sectors' slot 9 (`0x6c2950`) clears each of their task
  forces' mask and sets the owner's bit again through `0x49e520`; the
  empire's slot 9 (`tEmpire_v9`, `0x672960`) runs its sectors first and
  then empties every list (`0x6240b0`). After that, a task force goes
  on its owner's list only when it is made (the constructor
  `0x49bc30`), and on another empire's list when that empire's scan in
  the ageing step (`0x4a38f0`) sees it. The saves keep the lists
  (`AiMilitary::by_empire`, written by `tAIMilitary` slot 17,
  `0x5ceb20`): in the long game every one of an empire's own entries is
  a task force that did not exist in the save before, so the lists are
  emptied after the computer players' orders and before the orders are
  carried out. So the military looks at each of its own task forces
  once, in the turn after it is made: a defender it sends keeps its
  duty, and a free one is given a target or disbanded then. The port
  keeps the flag `TaskForce::fresh`, set by every new task force, read
  from the save's list, and cleared for every task force once the
  computer players' orders are made.
* **After a load** the military's list holds every task force of the
  empire, the saved ones first and so twice (`0x6108c0` makes each with
  the constructor, `0x49bc30`, `0x49e520`, `0x631d80`; original bug 104).
  The port does this when an original save is opened to play
  (`Fleets::relist`).
* **What an empire sees** (`0x4a38f0`, ported in `moo3_sim::sight`). The
  scan clears nothing and sets the mask of each task force it reaches
  (`0x49e520`). At a star where the empire has a system or a task force it
  sees every one (`0x4a3030`). Then it goes out from each of its systems
  (`0x4a33c0`, `0x4a31e0`) with a range (system slot `0x218`, `0x6dc3d0`)
  of 140 plus the `OffSensr` of its planet, the best of its planets
  (`0x6af060`), in the units of a lane's cost. It takes only lanes with
  both ends explored, never off-road ones: `0x4a3110` asks a lane for its
  mark of one explored end (slot 4) and for that of both (slot 6). A new
  lane has bit 0 set in both (`0x6dc990`), so the New Orions, slot 0, know
  every lane. It goes on to the next star when the lane costs no more than
  what is left, but never back by the lane it came by. Each time it goes
  on it marks the task forces at the star it goes on *from*, not at the one
  it gets to (`0x4a3338` passes the wrong star to `0x4a2d10`; original bug
  209). So at a star it reaches it sees them only if the range left takes it
  on by another lane. On a lane it sees a task force when the
  range covers the whole lane, or more of it than the task force is away
  from that end (`0x4a2da0`). A task force whose ships all have `Cloaking`
  above 1 is seen only at the empire's own stars (`0x49e590`). The saves
  keep the masks (task force `+0x1c`). An outpost with no planet of the
  empire's makes a system too, whose range is 0 (`0x6dc3d0` starts there and
  only planets raise it): it sees the task forces at its own star. So does a
  system the empire lost its last region in and still lists. The scan is the
  first thing the ageing of the galaxy does, so a star explored or a region
  settled later that turn shows nothing until the next (`Fleets::seen` keeps
  the masks). Over all stars and empires, the 71 saves of the long game and
  QA's three of turns 28, 50 and 59 (2026-12-29, `task_force_sight` test):
  every one of the 11,655 task forces the original does not see at a star,
  463 of the 464 it does, 32,731 of the 32,745 it does not see on a lane and
  604 of the 605 it does. Most of the 16 left are along a lane explored later
  in that turn, which a finished save cannot tell apart. The player's map goes by the same masks
  ([`fog-of-war.md`](fog-of-war.md), "Task forces on the map").
* **Its own task forces.** These are placed at their destination
  (`0x49de00`), at the turn they get there (`0x49cc80`). One whose duty
  (order 73, `+0x20`) is to defend a threatened system counts as that
  system's defense (`B`). Guards (kind 2) are also defense (`C`).
  Attackers (kind 5) are noted by target empire (`D`). Transports (`E`)
  are set apart. Every other task force is free (`A`): no order (-1,
  what a new task force has and what finishing an order leaves,
  `0x49bfa0`), kind 4, or a defender of a system no longer threatened.
  Kinds 0 (explore) and 1 (settle) are not gathered at all: the sector
  admiral's scouts and settlers own them. The port treats warship task
  forces (missions 0 to 3) with no colony target and no troops as the
  military's, and (7.4) loads kind 0 as `duty::EXPLORE`, which the
  gather leaves alone. Before that, every exploring task force loaded
  from a save counted as free and, with no target found, was disbanded
  on the port's first turn.
* **What a system defends itself with** (pass 159). After the gather,
  each threatened star where the empire has a system gets `0x632260(system,
  0)` added to its guards (`C`) at turn 0, with no task force behind it,
  and to a sum of its own (`[EBP-0x124]`). It is the hull points of the
  system's ships (`+0x94`/`+0x98`) whose design's mission is under 7,
  plus the least of its planets' defences (`0x632470`: planet slots 59
  with every base, 56 and 61, the bases, shields and orbital ships of
  "The New Orions' punishment"). The least starts from the largest
  number the fixed point holds (`-1` shifted without its sign), which a
  system with no planet would add. Mode 1 of the same function takes
  the most defended planet instead; nothing calls it. For another
  empire's system every ship counts and the sums are scaled by
  `0x631f30`, but the one call passes the empire's own.

**How much to send.** The ratio is what the empire has (reserve,
defenders, free task forces and what its threatened systems defend
themselves with) over all the threats, kept between 1.5
and 3 (`"1.5"` at `0x92256b`). For each threatened system, the empire
wants that ratio times the threat. The systems are sorted first
(`0x62d4a0`): the capital's; those with a Mobilization Center (system
slot 27); those with more than two star lanes and wormholes (star slot 21);
then by system `+0x88`, the empire's planets there with their values times
their regions added up (`0x6a79e0` passes it on; it is in the saves, and
matches the planets' own values in all of them), the largest first. The
second and third tests are written so that of two systems that differ,
*each* goes before the other (original bug 159). The sort of up to 20
systems (`0x63b920`) swaps the last one that goes before the best so far
into each place, so a deployment centre is looked after first only when
its star comes later in the list. The port does the same
(`military_ai::defence_order`). At each arrival turn `t` of the
threats (`0x62f990`; a threat arrives when it reaches the end of its lane,
`0x49cc80`), the threat is all that is there by turn `t` and the defense is
the defenders and guards there by then, with what the system defends itself with.
While it is less than the want, the military acts in two steps.

1. **It sends free task forces** (`0x62fde0` → `0x62ef00`), in map order
   (destination star, then arrival turn). A task force is skipped when half
   its strength is more than what is still needed, or when it has no way
   there. One under way is not skipped: it counts from the star it is
   heading for (`0x49cbf0`). The port left those alone until protocol 50, and
   so formed new task forces where the original calls others back (KLACKON's
   save of turn 202: 14 ships at Pinell; see
   [`landing-target.md`](../plans/landing-target.md)). It is skipped when
   the turns left on its lane (`0x49cc20`) plus the way there, which counts
   that lane once more (`0x49cda0`; original bug 193), are more than `t + 4`.
   Each one sent gets order 73 (kind 3, the system) and its route (order 64).
2. **It forms new task forces** at the nearest of the systems it gathers
   its fleets at (empire slot `0x330` over a tree from empire slot
   `0x334`'s systems, slot 205 `0x67c810`). Those are the stars of its
   planets with a Mobilization Center (`MoblCent`, planet slot 27
   `0x6a3770`), which planet slot 274 (`0x6a33a0`) says of the empire's
   capital too, and otherwise of a planet with the building on its list
   (pass 159; the port used the capital alone until then). The port
   takes the fewest steps along known links, then the lowest id. Sizes go from Armada down,
   but never below one size larger than the biggest task force already
   defending the system (`+0x48` `+0x64`). It stops two sizes below the
   first size it formed, after 10 task forces (`DAT_009055d0`), or once
   it has what it wants (`0x62f240`). For each size, the missions it has
   designs for (slot `0x3f0`) are drawn by `TaskForceRatios` (`0x686880`)
   from the squared weighted list with a `0.2` floor. These are long
   range (long range or planet destroyer ships), short range, indirect
   fire, carrier and recon. A mission is dropped when the free ships
   there cannot form it (`0x5a2100`). It is also dropped when the task
   force would be stronger than what is still needed, or than the
   reserve above what is kept back. The defense keeps nothing back:
   `0x62d5d0` passes 0 to both of its passes, and what it does keep only to
   the attack (row 9.4; the port kept it back from both, so it sent
   detachments where the original sends whole armadas). A detachment (size 0) is always
   taken. A task force that is taken gets its duty and route, and its
   strength comes off the reserve.

**Mode 1** (this call) also takes task forces from elsewhere, after the
free ones and the new ones (pass 75):

* **Guards.** When the defense is under twice the threat, it takes
  guards (duty kind 2) from systems under no threat (`0x62ff90`). No
  order 73 (`0x49be50`) passes kind 2 or 4 (checked in pass 161), but a
  settling task force left with only ships without pods is given kind 2
  directly (`0x49aef0`, `0x49bf50`; plan 9.36). The military only looks at
  task forces made since its last orders, so it seldom meets one.
* **Attackers and later defenders.** When the defense is under 1.5 times
  the threat, it takes attackers (`0x630040`), by target star, each by
  the same rules as a free task force (`0x62ef00`). Then it takes the
  defenders of the systems after this one in the list.
* **Where they go.** Those taken get the defending duty, and leave the
  lists they came from.

The New Orions stop after this call, and their idle task forces get
order 79. Other empires go on to attack and send troops.

**Mode 0** comes last, when there are threats. It runs the defense again
with a ratio of 3:

* each system wants three times its threat;
* it counts only the defenders it had when the turn began, not those
  sent or formed this turn;
* short of that, it sends what is still free and forms new task forces
  from what is left of the reserve.

"The biggest task force already defending the system" is looked for among
all the empire's task forces with that duty (`0x62fde0`), not only those the
gather took, and the first pass's own count by the second. So a system with
an armada on its way gets nothing more (row 9.4).

**In the port** both passes are `Plan::defend`. The New Orions' idle task forces are disbanded (pass 87, "Disbanding task forces").

**Releases before the defense.** After the gather, each threatened
system that has more defenders and guards there than its threat
releases what it can spare (`0x62eae0`): defenders, earliest first,
each one no stronger than what is left over, go free. What the system
defends itself with counts, so a well-armed system lets its task forces
go. Attackers whose target star no longer
holds a system of their target empire go free (`0x6302b0`). So do those
whose target empire it no longer fights, or keeps a quiet front with.

**In the port:** `military_ai::deploy`, called after the ship orders.
`military_ai::system_guard` is what a system defends itself with (with
its planets' orbital ships since protocol 107),
and `military_ai::gathering_systems` the systems fleets gather at; the
planet governor's "has `MoblCent`" reads the building too.
`TaskForce::duty` holds order 73's kind, target star and, for an attack,
target empire. Two new orders carry it. `SetDuty` (tag 36) gives an existing task force its duty; waypoints
send it. `FormTaskForceFor` (tag 37) forms a task force like
`FormTaskForce` and gives it its duty and route at once, as the
original does with `0x5a27d0` and orders 73 and 64. The engine never
acts on these duties: only the AI reads them.

## Attacks (the military, pass 73)

After the defense, the New Orions stop. Every other computer empire
attacks.

**The stars it knows.** For each other empire, these are the stars where
that empire has a system on its own list of threatened stars and this one
knows of it (`0x631e10`: the other empire's `+0x36c` set, slot `0x2f0`,
against this one's slot `0x324` set). So a system deep inside an empire,
with every lane out closed by its own systems, is never attacked. The New
Orions are never in it. Every star's turn (`0x6d4bf0`) fills that second
set: a star with a system of the other empire goes in once this empire
has explored it **or** is in contact with the other (`0x5bdf80`). So a
computer empire may attack stars it has never seen.

**Picking a target** (`0x630d20`):

* **Which empire.** An empire is a candidate when at least one of its
  stars can be reached from where the attack starts (`0x6d3d30`). When a
  new attack is formed, stars already under attack are left out. The two
  empires must fight when they meet (`0x5be180`), and the border policy
  towards it must not be a quiet front.
* **Its weight.** It starts at `400 - 10 x` this empire's casus belli
  band towards it, `- 10 x` its band towards this one (`0x5bdfe0`,
  `0x5be0f0`). Without a record, each band is its race's `RceDiplo`
  times 5. Then:
  * The weight is divided by 4 under a treaty and doubled at war.
  * Without a record, it is multiplied by `1 + x / -300`, where `x` is
    `SpeciesBaseRel` (`0x9e3844`) kept between -200 and 200.
  * A defensive front halves it. Policy 3 doubles it.
  * Against a person's empire at a difficulty above 1, it is multiplied
    by the difficulty. The code asks for the local player's number or
    type 2, so the player's empire under auto-run counts too (in the port
    since protocol 121).
  * If this empire already attacks that one (the gather's mask), it is
    doubled.
  * If a star is in the empire's `+0x35c` set it is tripled, or if it is
    in its `+0x38c` set it is multiplied by 1.5. `+0x35c` holds the
    systems it shares with another empire (`Empire::shared_stars`; see
    "The star sets" in [`diplomacy.md`](diplomacy.md)); the port applies it
    since row 9.4. `+0x38c` holds other empires' systems met inside this
    one's border (`Empire::met_stars`; see "Border and threatened stars").
* **The draw.** One empire is drawn from a plain weighted list (the
  "squared" byte is cleared) with a `0.2` floor. Unless the two are at war:
  * a casus belli band above 10 gives up;
  * a band above 4, or no record, makes a second draw between going ahead
    (the empire's weight) and holding off (2000).
* **Which star.** A star of that empire is drawn the same way, among those
  that can be reached and hold one of its systems. Every star has the
  empire's weight. The original works out `100000` over the length of
  the way to each star, scaled by 1.5 for stars already under attack,
  then adds the empire's weight instead. When any star in reach is in the
  `+0x35c` set, only those count, and with all of them under attack there
  is no target; then likewise `+0x38c`.

**A new attack** (`0x630b10`). It needs a reserve above what the empire
keeps back, and at most four systems already under attack. The target
is reckoned from the systems it gathers its fleets at. It forms task
forces there as for the defense (`0x62f240`), with these differences:

* the arrival turn is 20;
* it wants the whole reserve above what it keeps back;
* the duty is kind 5 with the target empire;
* sizes go down to one size larger than the biggest attacker already
  bound for the star, and never below a squadron.

**Free task forces attack** (`0x630560`). Every free task force not sent
to defend is grouped by where it is going. For each group, a target is
picked from that star; stars already under attack are allowed. Each
task force in the group gets kind 5, the target and its empire, and a
route there if it is going elsewhere. Those for which no target is
found get order 79. The port disbands the free task forces sent nowhere
(pass 87).

**Transports go along** (pass 160). The gather keeps every task force
of the empire with room for ground units (`0x49e3f0`: the `TrpCap` of its
ships added up, `0x49ab90`, whether units are aboard or not) apart from
the warships, whatever its duty: map `E`, by where it is going, with its
room. In the same step:

* When a group of free task forces gets a target, the transports going
  to the group's star get the same order (kind 5, the target and its
  empire). If the target is another star they get the route and move to
  the target's entry in `E`. The star's entry is then erased. So when
  the target is the star itself, the transports there get the duty and
  drop out of `E`: they are not counted as bound for the star when the
  troops are shared out below, and more are sent after them.
* After every group, the transports of each star left in `E` that
  nothing of the empire attacks (no entry in the attackers' map `D`,
  which by now has the new attack and the groups' targets) should get
  order 79. The loop (`0x630a50`) looks up the wrong star: that of the
  last group (`[ebp-0x5e]`, written only at `0x6305d7`), for every entry.
  So all are kept when that star is in `D`, and otherwise all get order 79
  (original bug 232; in the port since protocol 146). A group whose forces
  were all sent to defend counts as well: `0x62ff90` leaves it on the list,
  and a target is drawn for it. With no group at all the value is left over
  from the stack, taken in the port for a star not in `D`. Those disbanded
  leave `E`. Disbanding a task force (`0x49a340`) breaks up the
  forces aboard, the last first (`0x59d920`): the units go back to the
  pool to regroup for 5 turns.

So transports were meant to fly on only while warships attack where they
are going. When the attackers there go free (their target fell, or peace
was made) and pick a new target, the transports follow them; when the
attackers are gone, the transports go home.

**Then** come the troops for the attacks (below), and the defense again
in mode 0 (above). At the end, blocked task forces (`+0x2c`) get order
79 (not ported: nothing blocks a task force in the port).

## Troops for the attacks (the military, pass 74)

After the warships, a computer empire sends troops to the systems it
attacks (`0x6319c0`). Those systems are the targets of its attacking
task forces, including those it sent this turn.

**The share.** It counts the troops its ships can carry: the `TrpCap`
of its task forces (empire slot `0x248`) and of its free ships that are
not regrouping (slot `0x24c`, `0x673e80`). That total is split evenly over its targets, and always over
at least four. A target gets what its share is short of the troops
already bound for it: the gather's `E` map as the attack step left it,
the room (not the units) of its task forces by where they are going. The
port counted the units until 2026-12-24 and sent too many.

**Each target** (`0x631b20`). It forms transports at the nearest of the
systems it gathers its fleets at (as for an attack), with the route to
the target. It aims for an army of what is still needed:

1. **Picking a formation.** It takes the smallest formation of
   experience row 1 (`GCArmySize`) that holds that many units: a
   division, corps or army. If none does, it asks for a level that cannot
   be built, which halves the aim (step 4).
2. **Building the army.** It builds that army from its troop pool (the
   army builder, below).
3. **Building the transport.** It sets a task force builder with the
   army aboard (`0x5a11c0`) and builds a transport task force for it
   (`0x5a2100` with size 5, mission 5, stealth 0, which goes to
   `0x5a3190`; see `ships-and-task-forces.md`).
4. **Halving.** If the army or the transport cannot be made, it aims for
   half as many units (`0.5` at `0x92256f`, truncated) and tries again.
5. **Sending it.** Once both are made, the new task force gets order 73:
   kind 5 for the target star with no empire (`0xff`), and order 64 with
   the route. The need drops by the army's units, and the aim is kept no
   higher than the need.

It stops when the need is met, the aim reaches 0, or an army has no
units.

**The army builder** (`0x590ab0`, `0x592dc0` in mode 2, `0x592840`,
`0x5911b0`) uses the units in the empire's pool that are not regrouping
(`0x592420`).

* **Can a formation be built.** For each of the first five unit types
  (infantry to battleoids) and each experience row, count the units of
  that type at that row or above (`0x5924b0`). A formation of a level can
  be built when that count reaches half its size, rounded up.
* **Which formation.** Mode 2 tries rows 1 then 0, and at each row the
  types battleoids, armor, mobile infantry, marines, then infantry. The
  first that can be built is used.
* **Filling it** (`0x592840`):
  1. half its size, rounded up, of that type's least experienced units
     at the row or above;
  2. the rest of that type up to its size, units above row 0 first, the
     least experienced first;
  3. other combat units at the row or above, least experienced first,
     then by type, at most a third of its size, while there is room;
  4. support units (class 10 and up in `UnitTypes`) up to the square of
     the level plus one, a unit of each support type in turn, in the
     order the types first appear in the pool.
* **Checking it** (`0x5911b0`, the `ARMMINQT`, `ARMMAXSZ`, `ARMMAXOT` and
  `ARMMAXSP` rules). The army needs:
  * at least half its size (rounded up) at the row or above, of any type;
  * at most its size in combat units;
  * at most a third of its size in combat units of other types;
  * at most the square of the level plus one in support units.

**In the port:**

* The step is `military_ai::deploy` (its `invasions` and `invade`). The
  army builder is `ground::build_army`.
* Each transport is a new order, `FormTransport` (tag 38). It forms the
  task force at the star with `fleet::form_transport`, puts the units
  aboard as one force, and sets the duty and route.
* Landing the troops when they arrive is ported in pass 84 (below).
* Transports going along with the free task forces, and those
  disbanded, are in `deploy` (pass 160). A transport the port finds no
  way for stays where it was going. The turn's disbanding step now
  sends the units aboard back to the pool (`ground::disband_force`),
  for a person's task forces too.
* **Not ported:** the human player's army builder screen, which shows
  the same rules.

## Landing troops and bombarding (pass 84)

After a battle at a planet, `0x475bd0` runs `0x637080` for each side
that is a computer empire, with the planet, the side's task forces and
its bombardment power (`0x525c70`):

1. It does nothing at a planet with defense bases (planet slot 58,
   `0x6a9040`: missile, fire and fighter bases) or ships of its own
   (slot 60, `0x6a9660`: the hull sizes of the ships at the planet), at
   its own planet, or (for the New Orions) anything but their own
   branch, which sends a `tClearOrionSmackdownEvent`.
2. `0x637660` adds up the strength of the empire's troops aboard its
   task forces there. A force's strength (`0x59e160`) is the sum over
   its units of `Strength x hits left / Hits` (`0x59f2b0`).
3. `0x637560` reads the forces on the planet: the owner's strength, the
   first other empire found (the empire itself once one of its forces is
   found) and that empire's strength, and whether a force of the empire
   or of an empire it has a treaty with (`0x5be1d0`) is there.
4. With no troops aboard and no such force on the planet, it destroys
   the planet if a task force carries a planet destroyer (`0x6377e0`),
   otherwise it bombards at level 4 (`0x637720`: power x level / 4,
   planet slot 316).
5. If another empire's troops are there, it stops.
6. If the planet has people (slot 19) and the owner's strength is below
   the empire's (aboard, plus its own forces on the planet), every task
   force with troops lands them (`0x637770`, `tLandGroundForceEvent`).
7. Otherwise it bombards at level 1 and looks again, up to four times,
   landing as soon as step 6 holds.

**In the port** the step is `bombardment::phase` (row 9.60): once a turn
after the space battles, at the planet each side won by assault
([`ground-combat.md`](ground-combat.md), "The bombardment phase"), with
the up to four looks of step 7. Until then it was an order given every
turn at every enemy planet the empire's fleets stood at. Each force
counts with its empire's ground equipment (pass 197). Planet destroyers
came in pass 187 ("Destroying a planet" there).

## Colony and outpost targets (plan 8.10)

Send Colony Ship and Send Outpost Ship on the Planets tab send nothing.
They switch the planet on and off two lists the empire's military keeps,
and the military sends ships to the listed planets each turn, whenever it
has some. This is read in the exe, not watched in play.

**The lists.** Colony targets at military `+0x1dc`, outpost targets at
`+0x1e8`. An entry is a planet and a byte; a new one goes at the end. The
orders (`0x674c30`):

| Order | Does |
|---|---|
| 66, 69 | Add a colony target (`0x624f50`), an outpost target (`0x625e10`) |
| 67 | Set a colony target's percent (`0x625980`) |
| 70 | Set an outpost target's state (`0x6260d0`) |
| 68, 71 | Take one off (`0x6250b0`, `0x625f40`). Calls no ship back |

* The colony byte is how much of a colony is there or on its way, in
  percent; below 100 the planet wants more. It starts (`0x6252e0`) from the
  empire's own people there, its system ships aimed at it and its task
  forces aimed at it. A ship brings its colony pods times
  `StartingPopulation` for the planet's climate class (`0x625710`,
  `0x6257e0`).
* The outpost byte is 0 while a ship is wanted and 1 once one goes. It
  starts at 1 when any empire's outpost is there or a task force with
  outpost pods is on its way (`0x6265b0`).

**Each turn** (`0x626900`, slot 9 of the military), in this order:

1. `0x626980` drops planets with an owner from both lists, and planets with
   the empire's own outpost from the outposts.
2. `0x626ad0` (colony), then `0x626fa0` (outposts): at each listed planet's
   star that wants ships, each star once, the system ships there with the
   right pods and no target, from the last (order 65), then the task forces
   there with no mission and the right pods, from the last (order 73).
3. `0x6272e0`: the military's own choice for its system ships, for computers
   and under the Colonization policy.
4. `0x6274c0`: new colony task forces, for the list's planets while there are
   any, then for the military's own choice if it may.
5. `0x627e30`: new outpost task forces, for the list only.

Each planet is drawn (`0x625a70`, `0x626210`) by its worth among the listed
ones that want ships and are at that star or can be reached: from the stars
where the empire has no planet while there are any, else from its own. The
worth is the military's own (`0x6a81e0`) in mode 1: without the division by
climate, and without asking that the star be in reach of a colony. Each
ship sent adds its share (order 67, or 70 for an outpost). A person's lists
work with the Colonization policy off and before the empire may settle; the
military's own draw leaves the colony list's planets alone (`0x625240`).

**What a task force gives back** (`0x49bfa0`). When its mission to settle
ends without a landing (it is disbanded or given other orders) its share
comes off the colony byte, or the outpost byte goes back to 0. A destroyed
one has lost its ships by then and gives back nothing for a colony, but an
outpost target does open again. System ships never give anything back.

**A landing** (`0x49aef0`) that finds the planet taken, or a colony ship
that finds no room, takes the planet off both lists; an outpost ship that
fails takes it off the outposts. One that works leaves that to step 1.

A saved game has both lists after the AI's own targets, colony first
(`0x5ce630`, `0x5ce690`). They are empty in all 100 saves at hand.

**A planet that turns out to be taken** (written down for plan row 10.24; both versions alike). Send Colony Ship stays lit in 1.3 for a planet
whose holder the player does not know, so this can happen with the button too:

* **Listed when it is taken already:** no ship leaves. The next turn starts by dropping planets with an owner from both lists (step 1),
  before any ship is sent. Nothing is reported: the planet's mark goes.
* **Taken while a task force is on its way:** it flies on. At the star another empire's ships may keep it waiting, without a word
  (`0x49c6c0`). Otherwise it tries to land, fails, and its owner is told `ColonyFailedColonyExists` (or `OutpostFailedColonyExists`) with the
  planet and who holds it. The planet leaves both lists. The ships are not lost: the task force stays and tries again every turn, with the same
  report, until it is called back or sent elsewhere.
* **With the Colonization policy on**, or for a computer empire, the sector admiral then picks another planet of that star after the first
  failure, or disbands the task force if none is worth it or after the second (`0x65b200`, "Scouting" above). Its ships go back to the
  reserve.
* **A system ship** tries once, tells the same, and stays in its system without an order.
* A planet of the Guardian's fails the same way, but says nothing.

**In the port.** The lists and what changes them are `moo3_sim::targets`,
the sending is `ai::send_settlers`, run by a computer empire's orders and by
a person's advisers, and the buttons are `main_screen::planet_order`. The
lists count in the state's hash only when they hold something, and nothing
is drawn from the AI's stream for them when both are empty. The differences:

* The orders that set a byte (67, 70) are not commands. The sim counts a
  share itself when it carries out the military's order for a ship.
* A task force at a listed star with stars still to go to is left alone;
  what the original does with one was not traced.
* A ship with both kinds of pods is sent as a colony ship.
* Outpost task forces on their way are looked for each time (row 156 of
  [`original-bugs.md`](../original-bugs.md)).

**In version 1.3** (protocol 176, [plan](../plans/count-settlers-1.3.md)) the
percent is the count an entry starts with, made anew as each turn opens and when
a ship is sent or ends, at most 250; an outpost entry opens again when no ship
is on its way; order 36 leaves the list alone; and a task force that got away
from a battle is not asked.

## Colony task forces (pass 67)

`0x6274c0` (military slot 9, for computer empires) turns free colony
ships into colony task forces. It counts the free ships with colony pods
that are ready (the empire's `+0x3ac` list, `0x462300`, not `0x462470`)
and the open targets (the empire's candidates in state 0, the player's
list), and while both last and the task force builder can be set up
(`0x5a11c0(empire, 1)`, `0x5a2100(size 0, mission 6, stealth 0)`) it
takes a colony ship (from twelve buckets of the pool), draws its target
(the player's list first, `0x625a70`; else `0x6248f0`, as in "Settling
new planets"), finds the way (`0x6d3d30`), and makes the task force at
the ship's star (`0x5a27c0`, `0x5a27d0`: empire slot `0x148` makes the
task force, then order 55 puts each ship in its ring). It gets order 73
(kind 1, the target) and the route at once; the local player's own get
the `ColonyTFChristened` message. A drawn candidate is marked taken
(order 34).

**Outposts** (`0x627e30`, `0x626fa0`, read in pass 76). New outpost
task forces are made the same way, with these differences:

* the builder is set up for size 0, mission 7;
* the ship must have outpost pods (`0x462320`);
* the targets come only from the player's outpost list (military
  `+0x1e4` count, `+0x1e8` items; `0x626210` picks one);
* the message is `OutpostTFChristened`.

`0x626fa0` re-aims outpost task forces at that list. Only a person's
screens add to it (order 69, from `0x4cc0f0`), so a computer empire's list
is empty unless it took over from a person: it never sends outposts of its
own accord.

**In the port.** The new `FormTaskForce` order makes a task force of a
mission and size from the issuer's free starships at a star (`fleet::form_task_force`,
which the starting task forces use too). `ai.rs` `settle` orders one
colony task force (mission 6, size 0) at the star of each free colony
ship that has an open target within reach, while open targets last. The
new task force is idle the next turn, when `settle` draws its target and
sends it, one turn later than the original. (Later passes: the task force now goes
the same turn, from the whole reserve, and ships that wait are left out. The "twelve
buckets" are the twelve slots of the core ring of the builder, so the ship is the one the
builder took: the fastest, since network protocol 143. See
[`ships-and-task-forces.md`](ships-and-task-forces.md), "Building a task force".)

## In the port

`crates/moo3-sim/src/ai.rs`. The AI's orders are made from the state at
the start of the turn, before anyone's orders are applied, for every
computer empire in id order, from the empire's own AI stream; the
diplomacy answers come first, then the research ministry. The research
ministry splits last turn's points on a copy, nudges and rebalances the
sliders as above, and orders every field's and school's slider (raw, as
orders 58 and 57 with their last argument 1 are) and then the split
(`SplitResearch`, order 93). The empire's research turn spends along that
split. The goal and order 19 are "The research goal (pass 156)", below.
Not ported: the slider curves (`0x6552c0`, not read by the sliders). A
person's advisers: "A person's own AI player", below.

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
   and the rest, each in its own pass. The military's colony ships are
   ported (pass 64), and its scouts (pass 65).

## Garrisons (pass 85)

The military's slot 10 runs `0x628ad0` after the deployment and the
blocked colony ships, for computer empires only.

**The lists.** Every planet governor's run ends with `0x64f240`, which
puts the planet on up to two of the military's lists (`+0x2b0`,
`+0x2bc`, `+0x2c8`; entries of `0x20` bytes made by `0x628440` and
`0x6284f0`: the planet, a level, the wanted defence, `0.3`, the troops
and the shields). For a person's planet it does nothing.

* The planet's defence (slot 28, `0x697df0`) is `3t + min(3t, s)`: `t`
  the owner's units on the planet (`0x6a18c0`), `s` its `PltScAbi`
  modifiers (truncated) plus a quarter of slot 60 (the hull sizes of
  the ships at the planet).
* The threat (slot `0x4c0`, `0x697aa0`) is an exposure times the
  planet's value times its regions over 100 (slot `0x464`, `0x6a6ce0`:
  `+0x168` times `+0xfc`, the region count). The exposure is 2 when the
  planet's star holds two empires' systems (star `+0x130`), else 1 when
  a linked star (star `+0x48`) holds two, or one of another empire, else
  0.
* The unrest want (slot `0x4bc`, `0x697c00`) is the population times the
  planet's `PolitSec` modifiers plus 15% of the empire's oppression
  (`+0x200`) plus a quarter of its slave oppression (`+0x204`).

A planet whose threat is above its defence goes on the threat list
(`+0x2c8`, level 1). One whose unrest want is above it goes on the
second list (`+0x2bc`), else one whose unrest want times 1.3 is above it
on the third (`+0x2b0`), both level 0.

**The lists last (9.52).** Nothing empties the three lists but the end of
the military object, so each turn's entries come on top of all those
before, with the numbers they were made with ([original-bugs.md](../original-bugs.md)
row 101). When troops go out on an entry that wants more, the units (three
each) are added to that entry's troops and stay there. The builder
`0x591970` gives nothing for a planet that is not the empire's, so
drawing an old entry for a lost planet ends that list's draw for the
turn. The third list's entries ask for the plain unrest want; the 1.3 only
decides whether they go on it.

**The shares.** Empire slot 112 recounts the reserve: `+0x3c8` the pool
units not regrouping, `+0x3cc` those regrouping (slots `0x1c8`,
`0x1cc`), and through each sector's slot 78 (`0x6c2aa0`) `+0x3c4` the
units in the empire's forces (slot `0x1c4`). With `r` the `ReserveSize`
row for the war footing over 100, the forces should hold `(ready +
deployed) / (1 + r)` units, truncated; the shortfall `u` gives the threat
list `75u/100` less the others, the second list `45u/100` less the
third's, the third `20u/100`. The last quarter stays in the pool.

**The draw.** One plain weighted list (floor 0.2 x the average, as the
ship orders': the "squared" byte is cleared). The threat list's entries go in with weight `3v/50 +
1` (`v` the planet's value, unsigned) and are drawn while the list has
entries and the threat share is above 0:

1. `x = ceil((want - troops - shields) / 3)`, `y` the same with `want x
   1.3`; the planet asks for `min(y, share)` units.
2. `0x628560` builds a force: the smallest formation of experience row 1
   (`0x58f820`: division, corps) that holds that many, else an army, by
   the army builder (`0x592dc0`) in mode 2 for a level-1 entry and mode
   0 for a level-0 one, and places it on the planet (`0x591970`). When
   it cannot, the drawing stops.
3. The share loses the force's units; a share below 0 is taken from the
   next list's. When `x` is still above the force's units, the entry's
   troops grow by three for each and it goes back in with weight `2v/50
   + 1`. Otherwise, when the force has more units than `y`, `0x628680`
   gives order 78 to the owner's forces on the planet that have no more
   units than that excess, in order, the excess shrinking by each.

Then the second list's entries go in (weight `2v/50 + 1`, back in with
`v/50 + 1`) and are drawn while the second share is above 0, then the
third's (`v/50 + 1`). Entries left from an earlier list stay in the draw.
A last loop reads a fourth list (`+0x2a4`) for level-4 entries, but
nothing fills that list.

**The army builder's modes** (`0x592dc0`): mode 0 tries infantry,
marines, mobile infantry, armor, battleoids from experience row 1; mode
2 the reverse, also from row 1 (the transports' mode); any other mode
mobile infantry, marines, armor, battleoids, infantry from row 2.

**Order 78** marks a force (`+0x45`) to break up at the end of its
sector's turn (slot 45), its units going back to the pool to regroup.
That is before the turn's battles, so it does not defend its planet.

**In the port** (`military_ai::garrison`, after the deployment in
`ai.rs`):

* The lists are built each turn from the empire's planets in star and
  orbit order. The original never empties them (only when the military
  object goes), so old entries, with their old numbers, stay in its
  draws.
* The planet's value is the one its last turn left, as in the original
  (`planet_value::Valuer::kept`, below), since network protocol 160; before that
  it was worked out from the game as it stood ([plan](../plans/kept-planet-value.md)).
* Planet modifiers are the race's, the empire's technologies' and the
  planet's events'. The ships at the planet are the owner's base
  designs at the star. A star's links are its lanes, off-road links and
  wormholes.
* The units given to this turn's transports count as deployed, not
  ready.
* Order 78 is `Command::BreakUpForce` (tag 41), which marks a force on a
  planet (`GroundForce::breaking`). Marked forces break up in the
  galaxy's aging step, before the pools count down. A force marked twice
  in one turn is ordered once.
* The army builder's modes are `ground::build_army_in`.

## The planet's value (pass 86)

Each turn the economy (`0x6a79e0`, step 5 of a planet's economy turn in
`economy-turn.md`) stores at planet `+0x168` the sum of four scores, and
passes it and slot `0x464` (the value times the region count) to the
planet's system. Planet `+0x78` below 0 (no owner) gives 0.

* **Economy areas** (`0x6a6cf0`, at most 350). The cost of every
  technology the empire knows (`0x55be80` state 3) for each kind of
  economy area (the `DEA...` tags, `0x667940`): the sum of their `Cost`
  values. When the planet's general areas are all built (slot `0x48c`,
  `0x6a4170`: each region's areas at `+0x64` and `+0x68` without the
  flag at `+0xc`, over twice the regions, truncated: 1 only when all
  are there), each general area adds its own cost (area slot 40,
  `0x66a6f0`: its technologies' `Cost`) over its kind's total,
  truncated. That was meant to be 1 for an area built with every
  technology of its kind the empire knows. But slot 40 adds the entries up
  with `0x418260`, which takes `+` and `-` ones only, and every `Cost` in
  the sheets is an `=`: **the score is always 0**
  ([`original-bugs.md`](../original-bugs.md), 233).
* **People** (`0x6a72c0`, at most 200), from planet slot `0x2b8`
  (`0x695b60`): the race with the most people on the planet, the sum
  over the regions of that race's population limit (region slot 15,
  `0x6bc420`) as the cap, 85% and 75% of it, and the people. With `pop`
  the people (at most the cap): at 85% of the cap or more, `400 x (pop -
  85%) / 85%`; below that, `150 x pop / 75%` while under 75%, else `150 +
  50 x (pop - 75%) / (85% - 75%)`. All truncated. It also hands the race
  to the land score (0xff with no people).
* **Land** (`0x6a7030`, at most 300): each region's fertility level for
  that race (region slot 7, `0x6bc3c0`: `FertilityLevel` at the region's
  ecosystem density and the planet's climate class for the race, 1 for
  density -4) picks a share (levels 0 to 9: 0, 0, 0.1, 0.2, 0.3, 0.4,
  0.6, 0.8, 1, 1; `0x92a2a3`) of `300 / regions`. The sum loses up to 50
  for pollution: slot `0x1f8` (`0x6a0540`, the clean-up cost of the
  pollution left after the planet's spending, `0x6a0570`) less slot
  `0x1f4` (`0x69f2f0`: money available less three of the colony's fixed
  costs) when above 0. Truncated, 0 to 300.
* **Defence** (`0x6a76f0`, at most 150), the sum of:
  * `30 x` the owner's units on the planet over three per region;
  * `50 x` its missile, fire and fighter bases (`0x6a3790`) over
    `ceil(2.5 x regions)`, at most 1;
  * `70 x` the ships at the planet (slot `0x274`) over its places for them
    (slot `0x278`: `3 x +0x108 + 3`, three and three for each moon; once
    read as each race living there), at most 1;
  * `trunc(0.75 x` the largest hull the empire can build (empire slot
    `0x384`)`) x` those same places, at most 70.

**In the port** `planet_value::planet_value` works it out and the ageing step keeps
it (`Standing::worth`). Every turn rule goes by the figure kept
(`planet_value::Valuer::kept`), as the original's do. Until network protocol 159
only the classes and the choice of a planet to assault did
(`PastRules::worth_anew`, [every use in the original](../plans/kept-planet-value.md)):

* An area's cost is its buildings' `+` and `-` entries of `Cost`, so none, as the
  original's. Until network protocol 149 the port added the `=` ones
  (`PastRules::full_areas_add_worth`), and a game of version 1.3 does since 158: a
  point for each such area ([plan](../plans/full-areas-1.3.md)). After one turn from six of the original's
  saves (turns 60 to 249) 1,387 of 1,457 owned planets have the next save's value
  exactly, 664 before ([plan](../plans/planet-value-areas.md)).
* A region goes by the people living in it, an empty one by the people most
  of the planet is, for its limit and its fertility.
* The land score's clean-up cost uses the empire's price level for
  industry, without the planet's own effects.
* The ships at the planet are the owner's orbital ships there.
* Against the values in the saves of cthis's long game, turns 30 to 100:
  822 of the 868 planets with an owner are within 10 points, 160 of 173 at
  turn 100 (62 before the moons, the areas' own buildings and mixed
  peoples). The rest are planets settled since the original last worked the
  value out, and people grown since.
* The garrisons, the capital's move (pass 106) and the war losses (pass
  108) read the value. The planet exchange still leaves it out.

## Disbanding task forces (order 79, pass 87)

Order 79 (`0x49c1a0`, a two-argument AI order with 1) sets `tFlotilla`
`+0x09`. At the sector's turn (sector slot 45, `0x6c34a0`) every marked
task force is disbanded before anything else of it runs (`0x49c460`):
its mission ends (`0x49a340`: the ships go back to the empire), a local
person gets `TaskForceDisband`, and it is deleted. The flag at `+0x2c`
is set when a move is blocked (`0x639770`, the `ColonyShipBlocked`
step of the combat results, which also turns it back to its last star).

The AI gives the order to:

* the New Orions' task forces, after their defense: those not away
  (`+0x50`) that are blocked, or that have no order 73 (`+0x20` is -1);
* the free task forces the attack (`0x630560`) sends nowhere, and the
  transports going where nothing of the empire attacks;
* blocked task forces, at the end of the military's turn;
* scouts with nowhere to go (see "Scouting").

**In the port** (`Command::DisbandTaskForce`, tag 42): the order marks
the task force (`TaskForce::disbanding`), and the turn disbands it where
the original does: after the military's cuts and before anything moves, so it is in
none of the turn's battles (`GameState::end_marked_task_forces`, `Fleets::disband`).
One marked by order 77 is scrapped in the same pass. Marked ground forces
break up after the moves, before the planets spend. Until network protocol 70
all three came after the battles. The New Orions disband their task forces with no
duty, no colony target, no troops and no colony ships, leaving any they
gave a duty this turn; the free warship task forces sent nowhere are
disbanded after the last defense, not before it, so the last defense's
own picks stay. Idle scouts are disbanded too (row 9.4). A task force is blocked when it gets away from a space
battle ([`combat-and-columns.md`](combat-and-columns.md), "Retreats",
pass 162): the deployment leaves it out of its gather and disbands it
at the end, and the New Orions disband theirs with the rest.

The colony step now makes each colony task force from the one colony
ship it took (`Command::FormColonyTaskForce`, tag 43), as the original
does, instead of from every free ship at that star; free colony ships of
an obsolete design count, as the redesign only stops new ones being
built. Task forces carrying colony ships are left out of the deployment,
since the colony step, which comes first in the original, gives them
their target.

## The war footing (pass 89)

`0x61e300`, in the AI's slot 9 after the border policies, for computer
empires (player type 3, the New Orions too), sets two things:

* **Oppression.** Over the empire's planets (slot `0x2d4`), `k` gains
  one for each whose slot `0x2c4` is below 1 and loses one for each
  other, and gains one more when the smallest is 0. The oppression is
  then `min(expected, min(10, max(0, expected + max(k, 2))))`, with
  `expected` what the species expects under its government (`0x684fc0`,
  `Oppressometer`): so with `expected` between 0 and 10 it is always
  `expected`. When it differs from the empire's (slot `0x190`), slot
  `0x194` gives the order.
* **War footing.** `1` (`0x684fb0`, the same for every species), plus
  one for each other slot the empire keeps total war with (border
  policy 2 or 3, `0x5be080`), less one for each it keeps a quiet front
  with (policy 0); between 0 and 4 (`0x92187c`, `0x921880`). When it
  differs from the empire's (`+0x14c`, slot `0x298`), slot `0x294`
  (`0x67d5a0`) gives order 22 with setting 0 and the level (`0x678d40`
  stores it). The levels are `EconSettingMods`' rows: peace and
  prosperity, peace through strength, limited war, total war, holy war.

The footing picks the `EconSettingMods` row each turn (slot 47), the
`ReserveSize` the military keeps back and wants in its garrisons, and the
level of the military's build weights (`0x62cad0`).

**In the port** (`military_ai::war_footing`, `Command::SetWarFooting`,
tag 44, `Empire::war_footing`): as above, reading the border policies
this turn's own orders have just set, as the original carries those out at
once: in all 733 empire turns of the long game the saved footing fits the
saved policies. All the computer orders after that knows the new policies and
the new footing. (Until network protocol 47 the port read last turn's
policies, and was a turn late in 71 of them.) The
oppression part (pass 107, `military_ai::oppression`) sends
`SetOppression` (order 7) when the empire's oppression is not
`min(expected, 10)`, which is what the formula always gives (the clamps
are `0x921870` = 2, `0x921874` = 0, `0x921878` = 10). The computer never
sends order 1 (government) or order 8 (slave oppression): the callers of
their builders (`0x67d9e0`, `0x67d7c0`, empire slots `0x180` and
`0x19c`) are the player's screens and other objects' slots, not the AI.
So a computer empire keeps its starting government.

Checked again for row 9.5 (2026-12-21) with `CallSlot` on `+0x180` (slot
96, `0x67d9e0`, order 1) and `+0x19c` (slot 103, `0x67d7c0`, order 8),
whose only data references are the two empire vtables: the local
player's screens (`0x42acb0` at `0x42b602` and `0x42d9d0` at `0x42da95`,
on the empire of `[0x9d8d94] + 2` with the screen's setting); other
classes' slots of the same offset (`0x49a260`, `0x59fa5f`, `0x69be90`,
the bitmap code at `0x78a8f0`); and two getters that pass an
out-pointer, which the order builders do not take (`0x65c6b0` at
`0x65c71f`, `0x6b7fb0`). No AI path sends either order, so nothing is
ported.


## The finance adviser (pass 110)

`0x61e6d0`, from `tAIEmpire` slot 9 after the war footing, sets the
empire's ten budget items. It runs for computer empires with the rest
of their AI, and for the local person when their turn opens
(`0x4ac4b0`). The budget tab shows its orders at once, but a save made
during turn 1 still has the starting shares, so they are carried out
with the turn, before the person's own (see `save-files.md`). For a
person it plans only on turn 1 (the game's turn counter, `[0x9d8d94] +
0xa`, is 1; making a game sets it): from turn 2 on it stops before
planning and `0x61e5a0` sends items 4 to 9 as the turn finds them
(below, "Fixed items"; pass 158 re-read this: the array it sends is the
one just filled, not the empire's own) and the
person's own shares of items 0 to 3 (empire `+0xe0`). The shares stay
as they are, but each share order (`0x3c`, slot 280 `0x677af0` with its
flag set) works the item's amount out again from what is available now,
so a person's spending follows their income every turn (pass 131: in
autosaves 6 to 10 the person's amounts are each turn the saved shares
of the turn before's available sum, to the AU). So the sliders a player
finds on turn 1 are the adviser's, and after that their own. Player type 2 is the local person, 3 a computer.

**What it can spend.** `A` = empire slot `0x440`: `min(taxes (+0x30), 2
x gross product (+0x34) + treasury) + treasury` (slots `0x444`,
`0x448`), at least 0. The target `T` comes from the general budgetary
policy (`+0x150`, slot `0x29c`), with income `U` = taxes + `+0x328`
(debt interest, below 0) + `+0x334` (trade) and the treasury `M`
(`+0x9c`): 100 when `U` is 0; policy 0 `|U x 120 / 100|`; policy 2 `|U x
88 / 100|`; policy 1 `max(U + (M - U) x 25 / 100, 100)` when `M > U`,
`max(U + (M - U) x 20 / 100, 100)` when `M < U`, else `U`. `T` is at
most `A`.

**Fixed items.** Items 0 to 3 start at 0. Items 4 to 9 are what the
empire owes: 4 debt interest (`-+0x328` when below 0), 5 robotic labour
(`+0x2c4`), 6 negative trade (`-+0x334`), 7 tribute (`+0x340`, the
tribute paid this turn; the update after the orders pays it,
see [diplomacy.md](diplomacy.md), "Tribute (9.5)"), 8 the spies' upkeep
(intelligence office slot 30), 9 maintenance (`+0x2bc + +0x2c0`). The
adviser's income (`0x678050`) also counts the tribute received this
turn (`+0x33c`, slot 299). The port has these since 9.5
(`Empire::tribute_paid`, `tribute_received`, `tribute_item`,
`Command::TributeBudget`).

**Requests.** For the local person, the ministries' requests of kinds
59 and 60 (orders 59 and 60, through `0x61b720`) pin items in bands
(`0x61bb00` holds a value in one); when all ten are pinned, those are
the budget. The port's ministries make no requests, so every band is
open.

**The military's band.** `tAIEmpire` slot 12 (`0x620010`) adds up what
is spent: over every `tAIPlanet` (slot 12, `0x6523b0`) each category's
amount (budget x share / 1000, planet slot 253), the player's fixed
amounts (colony `+0x9e`) and pollution clean-up, plus empire `+0x10c`
and items 1 to 7 and 9 as they stand, into `+0x140`; the military part
(category 1's amount and fixed amount, items 9 and 1) into `+0x144`.
With the war footing's `MilSpendingFloor` `lo` and `MilSpendingCap`
`hi` (`0x6865f0`, whole percent) and `S = +0x140 + T`: the floor is
`S - trunc((1 - lo) S) - +0x144`, the cap `S - ceil((1 - hi) S) -
+0x144`, each at least 0, less maintenance, at least 0. When the cap
before maintenance is below maintenance, the adviser plans to spend all
of `A` (`T = A`) and works the band out again.

**Spy money counts too** (2026-12-26). The loop of `0x620010` leaves out item
8, but the long game's saves only fit with last turn's spy money in `+0x140`:
of 587 budgets 425 come out exact either way, 56 only with it, 2 slightly
better without it, 104 with neither (random draws). Where it gets in was not
found: the ministries' slot 12 does nothing (`0x61c6d0`), and `+0x10c` is only
added to by slot 285 (`0x65dc74`).

**Pass 218, logged live on autosave 6.** Two parts of those sums were
wrong in the port. The military part of `0x6523b0` is category 1's
amount (slot `0x3f4`) plus its fixed amount (slot `0x3ec`, colony
`+0x9e`'s first value): the port left out the fixed amount, 16 a planet
in the autosaves. The clean-up (slot `0x1f8`, `0x6a0540`) prices the
building of slot `0x2f4` (`0x69a260`: slot 363 at the planet's shares,
less terraforming and research) at the pollution the planet has now
(`0x6a0570` and the room left, `0x6a02c0`, read the colony's figures
and modifiers when called). The port read the copy the planet keeps from
its last economy turn, which a planet loaded from a save does not have
yet: all came out 0, so nothing was absorbed and every AU of building
cost twice. Ralio's capital (autosave 6) plans 144 AU of building in the
original (143 military, 1 improvements) where the port had 93. The
adviser now works the pollution out from the planet's figures with the
empire's modifiers, as the governor already did. Autosave compare:
military grants 22 to 29 of 36 empire turns, grants 24 to 29, research
24 to 30, unrest 32 to 34, treasury 20 to 22.

**Plan 9.65.** The queues that slot 363 reads there already hold what the
governors ordered this turn: they put their items straight in, before the
adviser runs. The port read the queues without them, and priced the
clean-up at the empire's modifiers where the original uses the planet's
own. Compare over 76 empire turns: treasury 11 to 21, military grants 28
to 40, grants 34 to 43, research 33 to 43, unrest 56 to 57.

**Computer only.** When `T` is at most items 4 to 9 together, and they
fit in `A`, those are the budget. When the treasury plus the turn's
net (slot `0x468`) is below `-0.9 x 2 x gross product`, it cuts items
8, 9 and 5, in that order, by the largest of that shortfall and the
smaller of twice the net and the shortfall against three quarters, and
stops there (ported in pass 158; see "Scrapping forces", below, for
the sums; the port has no robots, so item 5 is 0). After the
military's floor it may add spy money to item 8 (below; pass 138).

**Spy money (pass 138).** A computer empire then works out how many
spies it wants: `w = 2 x (r + 1)`, `r` the riskiest other empire to spy
on (office slot 26, `0x689bc0`: the largest of `+0x6c + 4i`, its own
left out; 0 to 3, worked out at the start of each turn by `0x689810`,
see `spies.md`, and also set by order `0xd`, which only the person's
screens send; with the original's band bug it is nearly always 0). The New Orions want at most
the game's turn counter over 47, and at most 5 (`0x9218e0`, `0x9218e8`).
That times the empires in contact (`0x5b3660`: relations whose `+0xc`
is above 0), less the places in the spy list (office slot 15, `+0xf0`,
empty places too), plus as many again, at least 5, when the product is
above 0 (`0x9218e4`), at least 0 (`0x9218e8`), and one more when that is
above 0 and empire `+0x350` or `+0x354` is set (`0x61fa20`), is what it
wants, `n`. `+0x350` and `+0x354` are the research goal's tag, which
order 19 stores (`0x674c30` case `0x13`; see "The research goal"), so an
empire whose research ministry has a goal wants one spy more (9.5; the
port reads `Empire::research_goal`). If `n` is above 0 it
rolls 1 to 10 (`range(1, 11)` on the AI stream): money is `(r + 1)
twentieths of `L`, plus `L / 2` on a 1, where `L` is what is left of `T`
after the military's floor; at most `max(n, f) x` the dearest spy, `f`
the free places in training (`0x6cdd10`: empty ones plus the room left
under `MaxSpiesPerBurner` and `SpyTotal`). The dearest and cheapest spy
are `SpyTimeCost`'s cost plus the dearest or cheapest
`SpyTimeCostbySpecialty1` cost (`0x6d08a0`, `+0x44`, `+0x48`), times the
empire's `SpyCost`, at least 1 (`0x6cd8e0`, `0x6cd9b0`). With money at
least the cheapest spy, it goes on item 8 (through the band clamp
`0x61bb00`, open for computers), and if that spends `T` the adviser
sends its orders at once. The intelligence budget then trains recruits
(`spies.md`).

The spies' places count empty ones, as the port's list keeps them too,
so an empire whose spies die keeps counting them and buys no more once
the places reach what it wants. In galaxy B's first 200 turns every
computer empire but one trains 6 to 10 spies; the one whose 8 spies all
died has 8 places for one contact and wants 7.

**Maintenance (pass 126).** Empire slot 44 keeps what the empire's units
cost a turn at `+0x2bc` (slot 334, `0x678770`, its ships) and `+0x2c0`
(slot 335, `0x678980`, its ground units), and the adviser's item 9 is
their sum. The rates are `UnitValues.txt` table `CostandValue`, column
`Maint` (`0x9c6010`, read by `0x563bc0`), one row each for buildings,
FLUs, ships in reserve (0.001), ships in service (0.005), armies in
reserve, divisions, corps and armies in service, spies and leaders.

* Ships (`0x4626b0`): the design's price (`+0xb0`, 10 without a design)
  times the reserve rate for each ship on the empire's own list
  (`+0x29c`), and the service rate for each ship in a task force's three
  rings (empire slot `0x3dc`), halved for `Systship` and ` Orbital`
  hulls. The sum is kept in 16.16 fixed point, so 0.001 is 65/65536, and
  truncated. The New Orions' autosaves show 1,040, which is exactly their
  ten kinds of warship in reserve at that rate; their 64 system ships are
  not in it, so system ships outside task forces are not on the reserve
  list.
* Ground units (`0x59f7c0`): the unit's price times the rate for units
  in the empire's pool (`+0x2b4`, armies in reserve) and, for each
  formation (slot `0x3e0`), its kind's rate (`+0x1e`: 0 divisions, 1
  corps, 2 armies). See "Ground unit upkeep (pass 157)", below.

Ported as `moo3_sim::fleet::maintenance`, `moo3_sim::ground::upkeep` and
`Command::MaintenanceBudget`, which the adviser sends with the
intelligence budget. The empire's update (slot 78) pays item 9 with the
others. After its orders it also asks the military AI (`0x632850`) to
cut its forces when item 9 plus one is below what they cost: see
"Scrapping forces (pass 158)", below.

**The rounds.** Military grants start at the floor (at most what `A`
has left after the other items). What is left of `T` is shared in up to
three rounds. Each round takes what is left at its start, `L`, and
gives in turn military grants 30%, grants to planets 30%, additional
research 30% and unrest 10% of `L` on top of what each has, until `T`
is spent:

* military grants up to the cap;
* additional research, in rounds 0 and 1, up to the research room
  (empire slot 51, `0x6b52d0`: the planets' research capacity less what
  their research money buys at the first price tier, `0x6a0ea0`);
* unrest up to what buying out the planets at 50 unrest or more costs,
  in round 1 also those at 20 or more, always at most all of them
  (`0x679950`: `ceil(unrest x gross / 100)` a planet, unrest at most
  100); round 0 and 1 caps are less what the item already has.

**Against the autosaves (pass 169).** Pass 134 found the computer
empires' unrest item far larger in the saves than the port's. Reading
`0x61e6d0` again beside the ten saved items of autosaves 6 to 10 found
what was wrong:

* The round caps on unrest work the other way round. In round 0 the item
  is raised to the *larger* of its tenth of `L` and what the planets at
  50 or more cost (less what it has), in round 1 the same with those at
  20 or more. Only the cost of all the planets holds it down.
* The spending total also has empire `+0x10c`: the money lost on the way
  to the planets with every grant (item 0, `ui-layouts.md`). Nothing
  found ever clears it. In the saves it grows each turn by 5% of the
  item, rounded up, so it counts as spending for the rest of the game.
  It is saved as the second number at `+0x108`.
* The room for additional research (slot 51) adds up every planet's
  capacity, but takes off only what the *last* planet bought. Planet slot
  51 hands one list of eight tier counts to `0x6a1490`, which clears it
  first. The last planet is the last gained of the newest system: the
  empire's sectors list systems, and systems their planets, in the order they
  were gained (until 2026-12-26 the port took the farthest out).
* The planets and the war footing already stand as this turn's AI orders
  leave them: the adviser's caller runs the territory's think and
  `0x61e300` first.
* Items 4 and 6 are real costs. A treasury that dips below 0 between the
  spending and the taxes earns interest at the debt rate, and the next
  turn pays it as item 4 (`economy-turn.md`, "Debt interest").

Five more figures now come in from a save: planets' own tax income (their
`+0x30`), debt interest (`+0x328`), trade (`+0x334`), `+0x10c` and the
order of the systems. Without the first, a loaded game's planets split far
too little money on their first turn.

Given the planet shares of the next save, the adviser's four items come
out to the AU for 22 of the 36 computer budgets (none before). Over a
whole turn of the port's own, the person's included, they do for 22 of
40 (4 before). What is left follows the planets' spending shares: the
original splits a planet's money after this turn's new items are in its
queues, where the port splits it before, and which items a governor picks
is drawn at random.

A step is unsigned: when a cap is below what the item has, the step
"below 0" takes all of `T` that is left (see
[`original-bugs.md`](../original-bugs.md)). Unrest under 10 is
dropped. `0x61e5a0` then sends order 59 for items 4 to 9 and order 60
for items 0 to 3, each share the smallest that buys the amount of what
is then available (`0x677c30`: `amount x 1000 / available`, raised at
most six times; at most 1000).

For a person (type 2) the adviser first reads the ministries' requests
of kinds 59 and 60 (`0x61b720` with `0x3b`, `0x3c`) into the bands; when
all ten items are pinned it sends them. Otherwise it plans, and with the
turn counter above 1 (`1 < [0x9d8d94] + 0xa`, at `0x61f39b` and in
`0x61e5a0`) it sends items 4 to 9 as clamped into their bands and the
person's own shares (`+0xe0`) for items 0 to 3. Earlier notes read that
test as "a game with more than one person"; it is the turn counter (the
same field the New Orions' spy want divides by 47), so the port's person
branch (`!computer && state.turn > 0`) already does it (9.5). The bands
stay open in the port, as nothing files requests of kinds 59 and 60.

The port: `moo3_sim::finance_ai`. Computer empires order it after the
war footing; a person's runs when turn 1 opens (with their other
advisers, below). The port sends items 8 and 9 of items 4 to 9, as the
intelligence and maintenance budgets.

## A person's own AI player (pass 111)

When a person's turn opens, `0x4ac4b0` runs their AI player
(`0x654780`) as a computer empire's is run, and the game's player-type
checks decide what of it does anything. Every check on the type in the
AI code (`0x61b000` to `0x660000`), with 2 a person and 3 a computer:

| Where | What it gates |
|---|---|
| `0x654780` | type 3 only: more ships (`0x653f90`), the ship orders (`0x654120`), the foreign office's senate step (`0x6202b0`) and, for slot 0, `0x638630` |
| `tAIEmpire` slot 9 (`0x61e230`) | type 3 only: `0x61e300`; the finance adviser runs for both (above) |
| `0x6378a0`, `0x6378f0` | new designs: type 2 skips them |
| `tAIMilitary` slots 9 and 10 (`0x6242e0`, `0x624380`), `0x628ad0` | a person's military makes no ship, deployment or ground troop requests; its build step (`0x6297a0`) runs for both; on turn 1 `0x6383b0` runs for a person |
| `0x626900`, `0x6274c0` | colonisation and new colony task forces: for a person only with the Colonization policy on (`[0x9d9148] + 0x48`, see "Settling new planets") |
| `0x6297a0` | the military's build step: for a person only colonies with planet slot `0x3c4` set and `0x478` (the ship queue's `+0x18` byte, colony `+0x30`) clear |
| `0x630d20` | a person's sector values count like the local player's |
| `tAISectorAdmiral` slot 9, `0x659eb0`, `0x65b200` | a person's sector admirals give no orders unless the Colonization policy is on, and then only re-aim colony task forces |
| `0x644c70` | the planet governor's scoring: an extra step for type 3 only, which sets and clears the planet's migration target mark ([`migration.md`](migration.md)) |
| `0x64f240` | the planet-defence value: type 3 only |
| `0x6585a0` | research sliders (orders 58, 57): a person's only on turn 1; the split (order 93) every turn |
| `tAISystem` slot 18 (`0x65ca10`) | type 3: the planets in the system's list `+0x70` are first made migration targets (`0x240`, `0x234`; see [`migration.md`](migration.md)); every planet's governor (`tAIPlanet` slot 18) then runs for either type |

So for a person, each turn, the planet governors fill every planet's
improvement and planetary queues (planet `+0x178`, the viceroy switch,
gates scrapping and the second queue; it is set when a planet is made
and cleared only by order 72), the military's build step fills the ship
queue of every planet with its viceroy on to three items, and the research ministry orders the split; on turn 1 the finance
adviser and the research ministry also set the sliders. The player then
changes what they like; their orders come after.

The port: `moo3_sim::ai::advisers`, run for each person when a turn
opens (and once when the game is made), in the order research,
governors, finance, colony ships (with the policy on), ships. The
military's turn-1 step (`0x6383b0`, the starting task forces) is done
for every empire when the game is made
([`ships-and-task-forces.md`](ships-and-task-forces.md)).

**The Colonization policy in the port (pass 161).**

* `Empire::auto_colonize` is the policy and `Command::SetAutoColonize`
  is order 80. The original keeps one byte for the machine's own
  player, outside the turn's state. The port's advisers run inside the
  turn on every machine, so each empire has its own setting and it is
  part of the state hash (only when on, so games without it hash as
  before).
* `ai::may_settle` is the byte at `+0x2f8`, kept as `Empire::may_settle`
  since protocol 126. `ai::orders` asks it before
  `ai::settle` for computer empires, and `ai::advisers` runs
  `ai::settle` for a person with the policy on. `settle` stands for
  both `0x6274c0` and `0x65b200`. `0x6272e0` (system colony ships)
  goes with the first (pass 181).
* A person's advisers' orders are applied when the turn opens, before
  the person's own. The original runs them with the person's orders,
  after the economy turn kept what the units cost. A colony ship put
  into a task force costs more than it did in reserve, so the port
  keeps each person's upkeep from before the advisers' orders
  (`GameState::kept_upkeep`) and holds the maintenance budget against
  that; otherwise the new task force looked like a shortfall and was
  scrapped.
* A save's byte sets the policy for the people in it
  (`gam::small::NoSync::colonization`). The saves looked at all hold 0.
* Computer empires now hold their colony ships at home until the stars
  next door are explored, so every sample game runs differently from
  turn 1.

## Research requests from space battles (pass 155)

The research goal lottery (step 3 of the research ministry, above) draws
from the requests other parts of the game file with research. The only
source found is the space combat results (`tCombatResultsForPlayer`). An
empire with no battles never has a goal.

**The stats** (`0x46d990`, for one empire). Over the technologies the
empire knows (its record's state 3), take the best value of each of four
stats, each at least 0:

| # | Stat | Read from |
|---|---|---|
| 0 | weapon reach | a `ShWepSys` part's accuracy falloff end (`tShipWeapon` `+0x68`) |
| 1 | weapon damage | its near damage (`+0x70`) |
| 2 | armour | an `ArmorCls` part's `ArmorVal` (`tShipArmorClass` `+0x38`) |
| 3 | shields | a `ShldTech` part's strength (`tShipShieldGenerator` `+0x58`), before any generator size |

**The results** (`0x46e320`, from `0x46ea70` when a battle ends). For
each side, the best of each stat over that side's empires is set against
each empire on the other side, and that empire gets an entry for every
stat where the ratio `best / its own` qualifies:

* above 1.7: level 3;
* above 1.4: level 2;
* above 1.1: level 1;
* above 0.9: level 0 (so even stats still ask);
* otherwise no entry;
* an empire with 0 of a stat gets level 3 when the other side has any of
  it.

The bands are the strings "1.7", "1.4", "1.1" and "0.9" at `0x8fd3e7`.

A side's results are built on the machine whose local player controls
that side (`0x46b180` sets the side's `+0x2c` flag; a side no person
controls is built on the host). So every battle files both sides' entries
once.

**The requests** (slot 11, `0x468970`). Each entry becomes a `0x18`-byte
request to its empire's AI (`0x654a30`, then `0x6202c0` into `tAIEmpire`
`+0x40`):

* `+0` holds the tag by the stat: `AccDisEn`, `NearDamg`, `  ShdStr`,
  `ArmorVal`. Armour and shields are swapped against their stats
  ([bug 28](../original-bugs.md)).
* `+8` is the job of the empire's slot `0x2c0(0)`.
* `+0xc` is the research job (slot `0x2b4(1)`).
* `+0x10` is the weight by level: 50, 300, 700, 1000 (500 for any other
  level, which does not occur).

On the empire's next AI turn, slot 9 ends with `0x620180`, which hands
each request whose `+0xc` is the research job to research (`+0x14`
list). The research ministry runs in slot 10, uses the requests in its
lottery, and clears them at the end (`0x61c260` on `+0x10`). A request
lasts one turn. The base's slot 12 (`0x61b680`) also adds to `+0x40`: the
planets' governors file theirs with it in the same turn
([`planet-governor.md`](planet-governor.md), "Asking for research").

**In the port** (`research_requests.rs`; `GameState::file_research_requests`
after the space battles). Each empire's `research_requests` are cleared,
then filled from the turn's battles. A port battle has one empire a side,
and each empire's stats come from the parts catalog of the technologies it
has finished. Next turn's AI reads them in its goal lottery (the next
section).

## The research goal (pass 156)

Step 3 of the research ministry, in full.

**The lists.** Three lists are made first:

* the projects **under way**: technologies at state 2 whose project is
  not complete and is funded at level 2 or more (`0x55bfe0(empire, 5, 2,
  1)`);
* the **slow** projects: the same, funded below level 2 (`0x55bfe0(…,
  0)`). A computer empire funds every project in full, so it has none;
* the technologies the empire got from Antaran artifacts (its record's
  `+0x30`, which only `0x55d5a0` adds to).

`0x654ca0` also notes the funding level of each project under way in a
shared map. Only the project start reads it, and that never runs (below).

**The tickets** (`0x656070`, `0x655650`). Every request is a ticket. Its
weight is the request's own (`+0x10`), plus a bonus from the leader of
the job that filed it, minus a distance:

* The bonus (`0x68f310`, the leader's slot 21) goes by the job's kind,
  which `0x6901b0` reads back out of the job's id: the first band of
  `0x929748` (`45 44 36 24 8 1`) at or under the kind picks from
  `0x9291a0` (`5 5 3 2 1 0`). The requests come from the military's own
  job (kind `0x25`, slot `0x2c0(0)`), so the bonus is 3. The military
  gives that job a leader on its first turn (`tAIMilitary` slot 1, order
  83), before any battle. A job with no leader gives 0.
* The distance is from the empire's seat (`+0x1c`, a planet) to the seat
  of the job's owner. The owner is the empire, so it is 0. With no seat
  the ministry's `+0x34` stands instead, which is 1.
* A planet's request has no leader (0), and its distance is from the
  capital's star to the planet's.

With `n` requests, `avg` is their average weight and `range` the heaviest
less the lightest; with none, `avg` is 10 and `range` 100. Four more
tickets follow. None of them stands for anything: a draw of one only sets
the weight.

| Ticket | Weight |
|---|---|
| `n` | `2 x range / 10 + avg` (the 2 is 7 less `0x658b10`, which always returns 5) |
| `n + 1` | `avg / 2`, plus `range` or `avg` (below) |
| `n + 2` | `avg / 2`, plus `avg` or `range` (below) |
| `n + 3` | `avg / 2`; twice the heaviest request for an empire with a technology from an artifact |

Tickets `n + 1` and `n + 2` come from the slow projects. For each, over
the fields the empire has, the levels it holds less the levels needed are
added up and divided by the number of requirements: its lead. Four
projects are kept: the one with the greatest lead (above 0) and the one
with the least, and the ones that need the lowest and the highest level
of any field.

* Ticket `n + 1` exists when the greatest lead or the lowest need was
  found. An even draw between the two (a list of its own, on the AI
  stream) picks one: the greatest lead gives `range`, the lowest need
  `avg`.
* Ticket `n + 2` likewise, between the least lead (`avg`) and the highest
  need (`range`).

The picked projects are stored at `+0x88` and `+0x90`, and nothing reads
them. The arithmetic is unsigned 32-bit. A ticket weighing 0 is not added
(`0x4201c0` returns at once), which is what happens to ticket `n + 3` with
no requests and an artifact: the heaviest of none is the lowest number there
is, and twice that wraps to 0.

**The draw** (`0x420760`, on the AI stream): by weight squared, leaving
out tickets under a fifth of the average square (the list's `"0.2"`). The
drawn ticket's weight goes to `+0x80` (`0x4204f0`).

**A winning request.** When the ticket is a request:

1. If a project under way has a value for the request's tag that is worth
   more than 0 (`0x6588c0`; the worth is `0x418ab0`, the governor's, see
   [`planet-governor.md`](planet-governor.md)), the stat is being served.
   Nothing more happens.
2. Otherwise the projects only shown (state 1, `0x55be80(empire, 5, 1)`)
   are scored (`0x656620`): the worth of the technology's value for the
   tag, plus 10 when the technology has one and is an ` Achieve` one.
   Those above 0 are candidates.
3. With no candidate, the tag becomes the goal (`+0x78`).
4. With candidates, each is rated by how many levels its fields are
   short: five times the shortfall in fields only seen, plus the
   shortfall in open fields. The lowest rating wins (the first on a tie),
   among those with any shortfall in open fields, and becomes the goal
   project (`+0x98`). There is no tag then.

`0x656620` also adds a second term (ported in pass 198): the first value
of the technology tagged `InfoWeap`, `InfoMisl`, `InfoGrnd`, `InfoGdAL`,
`InfoGdAM`, `InfoGdSh` or `InfoGdWp` names a row of the weapon
(`0x9bff88`), warhead (`0x97abf0`) or ground tables. The column is the one
the request's tag names (`0x5a73c0`, `0x58d400`), and its worth is added.
Of the four stats the military asks for, only `AccDisEn` and `NearDamg`
are columns, so this is how weapons, warheads and weapon modifications (by
the weapon they fit) serve a request: 140 of the 516 technologies.
`0x6588c0`, step 1, does not look at the rows, so a weapon under way does
not serve a request. (Before pass 197 these tags were written here with
their halves swapped, and the term was thought to be always 0.)
In the port the two values are kept as `AppRule::named`
(`ResearchRules::name_stats`).

**Not a start.** `0x656390` picks the goal project and then returns 0
whatever it found, so the caller never reaches the project start
(`0x6574c0`, "TechStartProject"). The goal project only leans the sliders
([bug 29](../original-bugs.md)).

**The sliders.** Before the nudges, each field the goal project is short
of (its level under the level the empire's copy of the requirement asks)
is moved up by 10, and its school by 10, both within their usual bounds
(`0x658040` finds the school of an open field; `0x658130`, `0x6582c0`).

**The order.** Order 19 goes out every turn with the tag (zero for none)
and the weight (`0x6562e0`), to the empire. It stores them at `+0x350`
and `+0x358` (`0x674c30`), and empire slot 211 (`0x67dc30`) returns them.
Two things read them:

* the spies' recruiting (`0x68c962`): the circle roll is 1 to 10 for an
  empire with a tag, 1 to 8 without ([`spies.md`](spies.md));
* what a technology is worth to an empire in diplomacy (`0x5b9cb0`): one
  with a value for the taker's tag gains `value x weight / 10` in the
  draw ([`diplomacy.md`](diplomacy.md), pass 182).

**In the port.** `research_requests::draw` is the lottery and
`research_requests::plan` what follows it; `ai::research` runs them
before its sliders, pushes the goal project's fields
(`research_requests::short_fields`) and sends the new
`SetResearchGoal` order last. The empire keeps it as `research_goal`,
hashed once it is set. `spies::budget` takes whether there is a tag.
Every field is open in the shipped data, so only the open fields'
shortfall is counted. With real data, eight games of one computer empire
given a request of weight 1000 for each stat in turn ended with a tag 6
times in 32, and the weight was always 1003 or 2006.

## Ground unit upkeep (pass 157)

Empire slot 335 (`0x678980`) adds up what the empire's ground units cost
a turn, and slot 44 keeps it at `+0x2c0` beside the ships' `+0x2bc`. It
returns 0 when the byte at `0x97a10d` is set; nothing in the program
writes that byte, so it is taken as clear.

**A unit's price** (`0x59f7c0`, and `0x59f6d0` for its scrap value). At
start-up `0x58f560` walks the technologies and, for each of class
`PlanSecu` with an `InfoGrnd` value, files its id under that value as a
whole number (the table at `0x9c2488`, read by `0x58f770`). A unit's
price is the first `Cost` of the technology filed under its type
(`+0x24`), when that technology's `InfoGrnd` value is exactly the type's
number (`0x6f4a50` is "not equal"). Without one it is 10. The shipped
tables have a technology for each of the eleven types, militia included:

| Type | Price |
|---|---|
| Infantry | 20 |
| Marines | 50 |
| Mobile infantry | 80 |
| Armor | 110 |
| Battleoids | 150 |
| Militia | 10 |
| Psy ops, commandos, hackers, magazine | 35 |
| Command center | 70 |

**The sum.** Each unit in the pool pays its price times the rate for
armies in reserve (row 4 of the `Maint` column, 0.004). Each unit of a
formation (`0x59dc10`) pays its price times the rate for the
formation's kind (`0x563ca0`): a division row 5 (0.003), a corps row 6
(0.002), an army row 7 (0.008), and any other kind row 4. The whole sum
is kept in fixed point and truncated once.

**A formation's kind** is the byte at `+0x1e`, which `0x59e020` names
"Division", "Corps" or an army. It is set when the force is made (order
49, `0x6c3d30`): the order carries three bytes, which the constructor
`0x59d4d0` keeps at `+0x1d`, `+0x1f` and `+0x1e`. The army builder
(`0x591970`) sends its unit type (`+0xb0`), its experience row (`+0xb2`)
and its level (`+0xb1`), so a force is of the kind it was built as. The
forces a ground battle makes for militia are divisions.

**In the port:**

* `ground::GroundForce::kind` is the formation's kind. The three orders
  that make a force (`LoadTroops`, `GarrisonTroops` and `FormTransport`)
  carry it as `level`; the military AI sends the level it built the
  army at.
* A person's forces are formed as the smallest formation of recruits
  that holds the units (`ground::formation_level`), an army when none
  does. The original's army builder screen has the player pick.
* `ground::unit_prices` is the price table (`FleetRules::unit_prices`),
  `ground::upkeep` the sum, and `GameState::unit_upkeep` adds it to the
  ships', so the finance adviser's maintenance budget covers both.
* In a sample game of four computer empires, ground units are under a
  tenth of what the ships cost at turn 150.

## Scrapping forces (pass 158)

The empire's update after the orders (slot 78, `0x6777c0`) pays the
budget items, item 9 last. Then, when item 9 plus 1 is below what the
empire's units cost (`+0x2bc + +0x2c0`, the ships' and the ground
units' figures the economy turn kept, which the finance adviser read
too), it has the military AI scrap forces: `0x632850(item 9, ships,
ground)`. Every empire's AI has a military, a person's too.

**When the item falls short.** The finance adviser sets item 9 to those
same figures every turn, for a person as for a computer, so the item
covers them unless something cuts it:

* a computer empire deep in debt: with `D` twice its gross product
  (empire slot 274, what it can draw on) and `H` its treasury plus the
  turn's net (slot 282, `0x678030`), when `H < -(D x 9 / 10)` the
  adviser takes `max(-(D x 9 / 10 + H), min(2 x |net|, max(0, -(D x 3 /
  4 + H))))` off items 8, 9 and 5 in that order, each as far as it
  goes, sends no slider any money and stops;
* a person's own order for the item (order 59), which the adviser keeps
  to within a tolerance. The port has no screen that sends one.

The net is income less expenses, each at least 0. Income (`0x678050`):
the gross product (`+0x34`) and `+0x38`, each times the empire's own
tax rate (`+0xa0`) and rounded, the senate's dues (`+0x338`), `+0x33c`,
forced labour, and trade (`+0x334`) and debt interest (`+0x328`) when
above 0. Expenses (`0x678120`): items 9, 1, 0, 2, 3, 8, 7 and 5 as they
stand, and trade and debt interest when below 0. So the taxes it counts
on are an estimate at the empire's rate alone, not what the planets
paid.

**The cut** (`0x632850`). The deficit is the units' cost less item 9,
in fixed point; nothing happens unless it is above 0. The local player
is told `MilitaryMaintReserveScrap` (no values). Every draw is from the
game's main stream.

*Reserves first.* Two lists, each filled from the last index to the
first: the units in the empire's pool (those whose `+0x32` is clear:
all of them outside a battle) and the ships on its reserve list
(`+0x29c`) that are not dead (`+9`). While the deficit is above 0 and
either list has something, `r = rng(0, 2)`; a ship is taken when `r` is
0 or no unit is left, and a ship is left; otherwise a unit. One is
drawn evenly from its list and taken off it:

* a ship takes its price times the upkeep rate for ships in reserve off
  the deficit (`0x4626b0`, halved for system ships and orbitals; 10 for
  a ship without a design) and is scrapped by the player's own scrap
  order (slot 242, `0x676c40`), which pays its price times `ScrapVal`
  for ships in reserve (`0x4625f0`), truncated, into the treasury;
* a unit takes its price times the rate for armies in reserve off the
  deficit and is scrapped by `0x675770`, which pays its price times
  `ScrapVal` for armies in reserve (`0x59f6d0`).

*Then the forces in service*, when the deficit is still above 0. Two
more lists from the empire's sector, again from the last to the first:
its task forces that are not on an expedition and not finished, and its
formations that are not aboard a task force (place kind `+0x3c` not 1).
The same draw picks between them (a task force on 0 or with no
formation left). The one drawn leaves its list, so each is cut once.

* A task force: its non-empty rings are listed (core, escorts,
  pickets). While the deficit is above 0 and a ring is listed, a ring
  is drawn evenly, then a ship of it; the ship pays its price times
  `ScrapVal` for ships in service into the treasury and takes its
  upkeep off the deficit, and a ring left empty leaves the list. Then,
  whatever the deficit, the troops aboard are cut to the room the ships
  left have (`0x49ab90`): units drawn evenly from the last formation
  aboard, each paid for and counted as a unit in reserve is, and a
  formation left empty disbanded. A task force with no ring left is
  deleted.
* A formation: while the deficit is above 0 and it has units, one is
  drawn evenly and scrapped as a unit in reserve is. Left empty, it is
  disbanded (`0x59d920`).

The upkeep a scrapped ship in service takes off the deficit is worked
out at the reserve rate, and so is a formation's unit's
([`original-bugs.md`](../original-bugs.md), 30).

`ScrapVal` is the `CostandValue` table's second figure, by the same
rows as `Maint` (`0x9c5cd0`, read by `0x563cf0`). With the real data
ships pay back half their price and ground units nothing.

**In the port:**

* `moo3_data::rules::fleet::load_scrap_values` reads the column
  (`GameRules::scrap_values`, `FleetRules::scrap_values`).
* `finance_ai::debt_cut` is the adviser's cut, in `finance_ai::plan`.
  `+0x38` is the ports' trade (pass 175); `+0x33c` and forced labour count
  as 0 in the net. A person's
  adviser now sends items 8 and 9 as the turn finds them (the spies'
  upkeep and the units'), where it used to send the items back as they
  stood.
* `force_cuts::cut` is the cut, called by `GameState::cut_forces` after
  `pay_budget_items`. `apply_orders` records each empire's upkeep
  before any order is applied, which is the figure the adviser read.
  It draws from its own stream (`ECONOMY`, 5), the empires in order.
* In a game of version 1.3 (plan row 10.13, protocol 156) a ship or unit
  counts for what it costs where it serves (`force_cuts::Counting::AsPaid`),
  ships with the senate's `FltMaint`. Troops the ships left cannot carry are
  scrapped only while something is owed; the others go to the pool, to
  regroup. The shortfall is worked out from what the units cost by then, if
  that is less than as the turn opened. The draws are the same.
* The port keeps no sector list of formations: they are listed by star,
  planet and place, so the same draws can fall on other formations than
  the original's would.
* The reserve list is the empire's star ships in no task force (see
  "Ground unit upkeep"). A scrapped ship is marked gone; a task force
  with no ship left is marked disbanded.
* Slot 78 first scraps the reserve ships the player marked on the
  fleet screen (the empire's mark array, `+0x2ac`); the port does too
  (`Command::ScrapShips`, `ui-layouts.md`, "FLEETS: short names, rows and
  scrap marks").
* The 400-turn and 200-turn sample games run exactly as before: no
  computer empire in them falls that far into debt.

## Antaran expeditions (pass 147)

`0x653f90` is called for every computer empire after its ministries (step 7
above). It returns at once for the New Orions (`+0x08`, the empire's slot, is 0;
the port sent theirs until network protocol 117). It needs at least one artifact
nobody has taken (`0x464970`: entries whose `+0`
is clear).

**How many it wants.** `want` is 1. With the Antaran win on (game
`+0x31`) it is the artifacts the empire holds (`0x464a50`: the entries
listing it) less those left, plus 7, doubled when conquest (`+0x30`) is
off. Holding four with one left doubles it again, whatever the
settings. Nothing happens unless `want` is more than the expeditions
the empire has (its list, empire slot 287 `+0x270`, count at `+4`:
every phase).

**The size.** The empire's reserve is counted again (slot 112,
`0x679470`): ready free ships, out of the delay box, of ship missions
below 7 (slot 126: the total at `+0x498`, by mission at `+0x4c8`;
slot 130 reads the total). With any, the size is `want / 2` held to 1
to 5 (`0x923864`, `0x923860`), then made smaller while three times the
size's `MaxShip` (`ShipNumbers`, `0x5a0420(n, 1)` on the table at
`0x97a398`; 0 past its rows) is at least the ready ships, but not below
1. If three times that is still not below them, it stops.

**Forming it** (`0x62d0a0`, the military, when it exists: the AI
empire's `+0x30`). The task force missions are put in a tree keyed by
how many ready ships of theirs the empire has, those with none left
out: long range (ship missions 0 and 2), short range (1), indirect
fire (3), carrier (4) and recon (6), as task force missions 0 to 4. From
the size down to 0, and for each size the missions from the most ships
to the fewest (a tie goes to the later mission, inserted to the
right and walked backwards), it sets up the task force builder with
the empire's first job of its `+0x25c` list (empire slot 176 with 0;
`0x5a11c0`, which takes the whole reserve, and failing stops it all),
and the first mission the builder can form (`0x5a2100(size, mission,
stealth 0)`) is made in the empire's first sector (empire slot 83,
sector slot 81, `0x5a27d0`) and sent with order 86 (`0x49e480`). One
expedition a turn at most.

**In the port** (`military_ai::expedition`, after the foreign office
and before the senate): `expeditions_wanted` and `expedition_size` as
above, then a new order, `FormExpedition` (tag 62), forms the task force
like `FormTaskForce` and sends it like `SendExpedition`. Ready ships are
the empire's free starships of ship missions below 7 with no wait. The
port's task forces form at a star, so it takes the star where the empire
has the most of them (the lowest star on a tie). The original's new
task forces of the military already hold their ships when the count is
made, so the port first forms the empire's earlier orders this turn
(`FormTaskForce`, `FormTaskForceFor`, `FormTransport`,
`FormColonyTaskForce`) on a copy of the fleets. Expeditions under way and
the artifacts taken are read from a save since row 9.4 (`original::fleets`,
`original::antarans`). In 30 single turns from turn 70 the port sends 9
where the original sent 12, all of size 1 in both.

## Choosing an enemy (pass 148)

`0x654120` runs right after the expedition step, from turn 11 (game
`+10`; the port's turn plus one) and only with the conquest win on
(game `+0x30`). The AI player record's `+0x18` (its player record, the
AI player's `+4`) is the empire it means to fight, `0xff` for none.

1. `wars` is the empires at war with it that it is in contact with
   (`0x5bdd60`). No one weighs `wars² x 10 + rng[1, 21)` (the AI stream
   `0x9d8ec8`), plus `100 - turn` before turn 100.
2. With no target it chooses again. With a target whose player slot is
   empty it orders none (`0x6546f0(0xff)`) and stops. Otherwise a roll
   of 1 in `rng[1, 51)` makes it choose again.
3. A squared weighted list (`0x4158f0`; the average share `"0.2"` at
   `0x92393c`, the largest share `"0"`) is filled when it has fewer than
   two wars or no artifact is left (`0x464970`). For each slot but its
   own with a player and a relation record (`0x5b3700`: its side):
   * the weight is a third of minus its casus belli (fixed point);
   * plus 20 x the slot's place in the newest power snapshot (`[0x9d9148]
     +0x44`, `0x6b9cf0`, `0x6ba1b0`: `+0x108`), when there is one;
   * plus 20 when the slot is a person (player type 2);
   * for an empire that exists (`0x6b4230`), `c` being the artifacts it
     holds that this one does not (`0x4649b0` lists): with the Antaran
     win off (`+0x31`) `5c`; on, when this one's plus `c` make five:
     if it is the target already, the target is kept and the loop ends
     (no one else is weighed), else 200 and a new choice; on otherwise,
     `10c`;
   * it is added (`0x4201c0` mode 2, truncated) only when above 0 **and**
     a flag is set that only the "make five" case sets (bug 26 in
     `original-bugs.md`): the other weights are dropped.
4. No one (`0xff`) is added last, whatever happened.
5. When choosing, one draw (`0x420760`, which also gives the drawn raw
   weight). An empire drawn gets order 91 from this one (`0x5b30b0`):
   `CasusBel +=` minus its weight, halved (towards zero) when they are at
   war, on this one's side (`0x5b4b50`, so damped). Then order 92 notes
   the choice (`0x6546f0`), an empire or `0xff`.

Nothing else reads the target that we found.

**In the port** (`military_ai::fight_target`, after the expedition and
before the senate): as above, with `Empire::fight` for the target and
two new orders, `AddCasusBelli` (tag 63, order 91) and `SetFightTarget`
(tag 64, order 92). "A player in the slot" is an empire the game has,
alive or not; "exists" is alive. The ranking is
`events::rank(&events.power)`.

## Making a game (pass 110)

`tGameStateMakeGame` slot 4 (`0x4c68e0`) creates the game (`0x4c62d0`),
then ages the galaxy once (`0x4ac190`, the turn's last step), saves the
first autosave and opens the first turn. So turn 1 opens with every
planet's output, the empires' taxes, research and the senate's trade
already worked out. The port does the same in `GameState::with_empires`;
that pass draws its random numbers with turn key 0, which no turn uses.

**The homeworlds are staffed first** (2026-12-27). In `0x4c62d0`, after
"Placing Civilizations", each empire's slot 74 (`0x128`: the starting
government, and its tax rate on the capital) is followed by its slot 31
(`0x7c`, `0x6772a0`, then the sector's `0x6c4320` and the planet's `0x6988e0`),
which staffs every planet it has. Only then come the senate (`0x5c1000`) and the
starting ships (slot 76, `0x130`). So when the galaxy ages, the government area reads a colony
factor (planet slot 136, `0x698ba0`) of 1.10 to 1.25 where the port had nobody at work
and so 1. The buildings on the planet and in its regions (`BscSysMd` and `SWLEMMod`,
0.125 jobs each) do not count yet: their values come through modifier lists first built
in `0x4ac140`, as the galaxy ages. The areas' jobs and the buildings in the areas do
(`0x669880`). Ported as `economy::first_staffing`.

With it 93 of the 102 home planets in ten of the original's first autosaves have a like in 60
of the port's new games, to the last bit in food, minerals, industry, research, gross product,
balance, colony factor and idle people; none had before. The other nine differ in one or two
figures only; not looked into further.

Three things on turn 1 are chance in both games, not faults: the tax rate (a Sakkra start is
government 2 four times in five, 20.6%, else government 1, 17.0%), a research funding of a few
percent or of some thirty, and research points in the top bar (the senate's trade: every member
has some, hardly anyone else).

**What a government does counts from the first order** (2026-12-27). Loading fills every
empire's modifier lists (`0x4ac6c0`), so a loaded game's first orders have them. The port left
them empty until the first turn was over, and the governor, choosing by `0x64fa40`, put industry in
the first of two regions that tie without them (`plans/early-economy.md`). A game made in the
port has them from the start.

## The New Orions' punishment (pass 149)

The New Orions' AI military keeps one empire to punish at `+0x27c` (a
byte, 0 for none: the New Orions are slot 0, so they can never mark
themselves). `0x638610` sets it, but only in the New Orions' own
military (its empire's `+0x14`, the slot, is 0). Four callers:

* their answer to the messages they read (`0x620a70`): a declaration of
  war (kind 14) from an empire marks it;
* a bill's turn (`0x5c3c50`), when the New Orions are a computer player
  (`0x62d040(0)`): a total war bill (class slot 2 gives 6,
  `tDeclareTotalWar`) against them marks its proposer when it is
  proposed, and their own total war bill marks its target when no one
  seconds it;
* a planet's ownership check (`0x69c8b0`): a New Orions planet all of
  whose regions now belong to one other empire marks that empire, when
  the planet's `+0x148` byte is set (not identified) and the New Orions
  are a computer player. The port marks the attacker that conquers a New
  Orions planet in a ground battle (`fight_ground_battles`).

Empire `+0x294` (slots 108 read, 109 add one up to 4, 110 clear): the
constructor (`0x6714a0`) sets 11 for slot 0 and 0 for the others, and
the empire's turn (slot 44, `0x6736f0`) adds one for slot 0 only. Making
a game ages the galaxy once, so the New Orions open turn 1 at 12. For
the New Orions it is the turns since their last punishment; for others,
slot 109 counts how often they were punished.

The punishment itself (`0x638630`, run last in step 7 of `0x654780`, for
slot 0 only) waits until the counter is at least 5 and an empire is
marked:

1. A lottery of the marked empire's planets (its list slot `0x2d4`),
   each weighted by `round(slot 0x4c × 10)`, draws one (`0x420760`).
2. The strike aims for the planet's defences (slots `0xec(0xff)`,
   `0xe0`, `0xf4`), the ships at its star outside task forces (star slots
   `0x15c`, `0x14c`, design `+0x80` each) and the marked empire's task
   forces there (`0x49e340`: their rings' design `+0x80`), at least 100
   (`0x6f4500` is "less than"), times `1.5 × (n + 1)`, where n is the
   marked empire's slot 108 (how often it was punished). Planet slot 59
   (`0x6a91d0`, with every bit) is its ` MisBase`, `FireBase` and
   `FightBas` values (slot 373 over its buildings) and slot 56
   (`0x6a8ef0`) its `PlanShld`, each, when above 0, times `5 ×` the
   `ShpCpcty` of its owner's largest hull (empire slot 225 names `  Hull00`
   to `  Hull13` through `0x49f540`; `0x55d6d0` finds the value, 0 when
   none). Slot 61 (`0x6a96b0`) adds the planet's own ships (`+0x194`).
3. A route goes from the New Orions' capital star to the planet's
   (`0x6d3f40`, mode 4). From size 5 down to 0 (`local_238`), while the
   strike is short of its aim and fewer than 10 task forces are formed
   (`DAT_009055d0`): the missions the New Orions have designs for (slot
   `0x3f0` with style 2; mission 0 also for ship mission 2) are drawn by
   `TaskForceRatios` (`0x686880`) from a plain list with a 0.2
   floor. The builder takes the reserve (`0x5a11c0`; when it cannot, the
   size ends) and forms the mission at the size (`0x5a2100`); a mission
   it cannot form is dropped. A task force whose ships' design `+0x80`
   add up to more than twice what is still wanted ends the size, unless
   the size is 0. Otherwise it is made at the capital star (`0x5a27c0`,
   `0x5a27d0`), given order 73 (kind 5, the planet, the marked empire)
   and order 64 (the route), and its strength counts.
4. When the strike reaches its aim: the marked empire's slot 109 (one
   more punishment, at most 4), the mark cleared and the New Orions' slot
   110 (their count back to 0). Otherwise the task forces are broken up
   again (`0x49c1a0`).
5. When the strike force arrives: after a battle at a planet,
   `0x637080` runs for the New Orions' side too. It stops at a planet
   with defence bases (slots 58 and 60) or their own. Otherwise it takes
   the first of their task forces there that is alive and reads its
   order 73 (`+0x24` the planet, `+0x27` the empire). When they are at
   war with that empire (`0x5bdfb0` gives 3), or this is the planet and
   its owner is that empire, it bombards at level 4 (`0x637720`). At that
   planet it then posts a `tClearOrionSmackdownEvent` with the task forces
   and, when the owner is still that empire, the owner. The event
   (`0x5a6e10`) clears that empire's count (slot 110) and breaks up every
   task force of the list that is still alive (`0x49c460`), at once.

   So a strike held up on its way bombards there as well when the New Orions
   are at war with the empire it is for, and goes on: Barnard on turn 59 of
   the long game, on the way to Ching. Ported with protocol 112 as
   `bombardment::Place::strike`, after the battle like any computer's step
   ([plan](../plans/long-game-battles.md)). Until then
   (`PastRules::strikes_at_target_only`) it was as the next paragraphs say.

The port has the mark (`Empire::smackdown`, the order `MarkSmackdown`
that the New Orions' AI sends in its answer to a declaration of war) and
the counter (`Empire::smackdowns`).

**The strike in the port (pass 150):** `military_ai::smackdown`, after
the senate step, for the New Orions only. A mark among their orders this
turn counts at once, as in the original. Their task forces form at their
capital's star from the free starships there, once the orders so far
this turn have formed theirs on a copy of the fleets (as for an
expedition), and go out with `FormTaskForceFor` (attack duty against the
marked empire, its route along known links, none when there is no way).
The planet's own ships (slot 61) count since protocol 107. A strike that reaches its aim ends with the new order
`PunishEmpire`; one that does not is still sent and breaks up at the
turn's end (see below). With no known way to
the planet's star, the strike takes the shortest way over every link
(`military_ai::any_route`): the original's way (`0x6d3f40` with flags 4)
is not traced, and the New Orions explore little.

**The arrival in the port (pass 151, until protocol 111):** the New Orions' orders run
`military_ai::smackdown_arrival`. There are no battles at
planets yet, so it runs each turn for their attack task forces that are
not moving and are at their target star. Base designs of the owner at
the star stand for defence bases, as for other empires. The port's duty
keeps no planet, so any planet of the marked empire at that star is the
target. The bombardment is a `Bombard` order for each task force. The
event becomes the new `EndSmackdown` order (the victim's count back to
0) and `DisbandTaskForce` for each task force, which the port carries
out after the bombardment. When no planet of the marked empire is left
at that star, the task forces just break up.

**The strike that fails, and loaded games (7.4):** in the long autosave
game a Jeloeriue home fleet of 4 ships vanished between turns 46 and 47.
It was the punishment strike: Jeloeriue had declared war on the New
Orions, who marked it and struck its home star the same turn. The
surviving 1-ship guard is in the retreat state in the next save (set only
by the combat results, `0x639770`), and the home planet lost three
quarters of its people to the bombardment. The game holds three such
strikes, each right after an empire goes to war with the New Orions
(turns 46, 60 and 68).

- The counter is in the save: empire `+0x294` (`Player::smackdowns`).
  For the New Orions it climbs by one every turn (41 at turn 30, 91 at
  turn 80) and never goes back to 0, so every strike of that game fell
  short of its aim. The port loads it; without it a loaded game's New
  Orions waited five turns before they could strike.
- A strike short of its aim is still sent. The original has already
  given each task force its orders (73 and 64), and the order to break
  up (79, `0x49c1a0`) takes effect at the sectors' turn, after the task
  forces have moved and fought. The port's new order `AimSmackdown`
  (target, planet, `call_off`) marks the New Orions' task forces formed
  this turn against the target with their planet
  (`TaskForce::strike_orbit`, order 73 `+0x24`, loaded from saves too),
  and with `call_off` as breaking up at the turn's end.
- The arrival runs after the turn's space battles, for the stars where
  the New Orions fought (`GameState::smackdown_arrivals`), as well as
  from their AI each turn. Only the planet they were sent at is
  bombarded.

Long game (654 empire turns): gross 89 to 90, treasury 42 to 41, taxes
in and region unrest unchanged. Jeloeriue at turn 46 now has a gross of
16146 against the original's 16692 (20245 before); Aequaanor at turn 60
22821 against 25636 (30919 before). Region unrest at Jeloeriue's turn 46
is further off (1941 against 533, -379 before), and Neea's at turn 68
too (2166 against 1065): not traced. Not loaded: the mark itself
(military `+0x27c`).

### After the strike: region unrest (7.7, 2026-12-18)

Probed against the long game's `AutoSave_00046`/`00047` and
`00068`/`00069` (`MOO3_RE/longrun`). The unrest rules match; the gaps
come from what the battles leave behind.

* **Jeloeriue, turn 46.** The extra unrest at the home system (star 3)
  is all piracy (`UnrestBad` row 2, 3 a point, see
  `government-unrest-research.md`): the port's piracy there was 24, the
  original's about 12 (13 read from the next save). Every other entry on
  the regions' lists matched. Piracy is the peopled regions less the
  guard, so two things the battle left differ:
  * the guard: the original kept a ship of design 25 (`StrDesLR099`,
    hull 5) and orbit 5's `SpaceBas` and `BeamBase`; the port's battle
    destroyed the ship and beat all three planets, so every one lost its
    bases. Which ships and planets a real-time battle destroys is 5.11.
  * the people: the bombardment killed more in the original. Explained
    2026-12-29 ([plan](../plans/strike-power.md)): which ships strike is
    dice, and the original's losses fit five `Orion IF`, not the port's
    five of three kinds. Three rules differed, all ported with
    protocol 94. The strike (`0x637080`) bombards once at level 4 with the
    whole side's power and is told once, not once for each task force; a
    missile rack fired empty in the battle adds nothing (`0x525c70`); and
    a planet's caves make no room on its moons
    ([`population.md`](population.md)). The strikes of turns 46, 60 and 68
    now leave the people the original's do, to the last digit of the
    food they need.
* **Neea, turn 68.** Not the strike: at star 37 the port's dice made two
  of JR-483-KAIC's planets (orbits 4 and 5) revolt and join Neea, the
  original's only one, so the port's Neea holds an extra planet in revolt
  (1,143 unrest). Revolts roll the port's own dice, so this is not a rule
  gap.
* **Fixed: the reserve is at home.** After the strike, the original's
  New Orions had every ship back at Orion (`AutoSave_00047`): a disbanded
  task force's ships go to the empire's reserve (`+0x29c`,
  `tEmpire_v236`, `0x676980`), which is at no star, and the import puts
  it at the home star. The port left them at the star where the task
  force disbanded, where no new task force forms (they form from free
  ships at the capital), so a strike's ships were lost to later strikes.
  `Fleets::disband` now puts them at the owner's home star. The one-turn
  compares are unchanged (long game region unrest 164 of 654, treasury
  41), as the ships only matter on later turns.
