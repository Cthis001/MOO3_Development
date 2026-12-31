# Ships and task forces

Plan item 3.9. Addresses are in the GOG v1.25 `moo3.exe`. Ported in
`crates/moo3-sim/src/fleet.rs`; the tables are read by
`moo3_data::rules::fleet`.

## Starting ships (`StartShips.txt`)

The empire's set-up (`tEmpire` slot 76, `0x672d40`) reads
`StartingShipDesigns`. Each row names a design file (`Scout Ship.shp`),
a count, and the species and race it is for.

1. If any row has the empire's species (empire `+0x80`) and its race (the
   race number that `0x6cb1d0` finds for the species and race at
   `+0x81`), only those rows are used. Otherwise the rows with species
   and race both below 0 are used. In the shipped file the special rows
   are all for the New Orions (species 19).
2. Each row's design is loaded (`0x49f070`). If it loads, it joins the
   empire's designs (`tEmpire` slot 245, `0x677030`: the design's index
   is the next free one, list at `+0x2cc`), even when the count is 0.
3. Then `count` ships are made (`0x673140`). Where each goes depends on
   the hull style code (`0x49f150`):

| Code | Goes to |
|---|---|
| `Orbital` | the home planet's list |
| `Systship` | the home system's list |
| anything else (`Starship`) | the empire's free ships (`+0x29c`), for task forces |

A flag at `0x97a10c` can keep these ships from every player but slot 1.
It starts at 0 and nothing in the exe writes it (only `0x672f3b` and
`0x67308c` read it), so every empire gets its ships, as in the port.

The shipped rows for every empire make 8 designs and 6 ships: 1 colony
ship and 2 scouts (star ships), and 3 Hawk Defense system ships.

## Design missions

A design's `+0x48` is its mission, a row of `TaskForceRules`
`MissionShipRules` (see [`ship-designs.md`](ship-designs.md); the reader
calls it `mission`). The shipped designs agree with their names: colony
8, outpost 9, scout 6 (recon), troop 7 (transport), Hawk Defense 1
(short range), Orion CR 4 (carrier), Orion IF 3 (indirect fire).

## Task force rules (`TaskForceRules.txt`, read by `0x5a0c80`)

| Table | Reader | What |
|---|---|---|
| `ShipNumbers` | `0x5a0470` | by size (detachment to armada): `MinShip`, `MaxShip`, `Pickets`, `Escorts`, `Mission` (ships that must fit the mission); read by `0x5a0420` |
| `MissionShips` | | by task-force mission: `EscortRulesApply` (`0x5a0690`), then one column per ship mission (`0x5a06b0`); 1 means a mission ship |
| `MissionShipRules` | `0x5a09d0` | by ship mission: `Core`, `Escort`, `Picket` (the rings it may fill, `0x5a0940`), and the AI's design and speed settings. Kept only when the table has exactly 10 rows |

## Building a task force (`0x5a2170`)

The builder starts from the empire's free star ships (`0x5a11c0`), **the fastest
first**: each time it takes them from the reserve it sorts them (`0x5a3a90`) by
warp speed (design `+0x90`), then by sub-light speed (`+0x88`), both falling
(`0x5a42e0`). Ships of the same speeds come out mixed
([original bug 119](../original-bugs.md)), or as they stand in the reserve with the
switch for a repeatable game on. So every task force takes the fastest ships that
fit, and a transport's core, filled from the end of the list, the slowest
transports. Until network protocol 142 the port took ships in the reserve's order
(`PastRules::ships_as_listed`; [plan](../plans/fastest-ships-first.md)). In 431
turns of 24 late games where the reserve held colony ships of different speeds the
original sent the fastest on 417; on the others the faster ship may have come into
the reserve that turn. With the size's numbers `min`, `max`, `pickets`,
`escorts`, `mission`, and the empire's two size settings `a` and `b`
(empire `+0x210` and `+0x211`, each capped at 4; the starting government sets
both to 4, `0x685140`, and nothing else writes them, so a task force
always fills to `MaxShip`):

```text
span        = (max - min) * a / 4
fill_to     = min + span
core_target = b * span / 4 + mission
escorts     = 0 unless the mission's EscortRulesApply is set
```

1. Mission ships (value 1 in `MissionShips`), in order, until
   `core_target` are taken: each goes in the core if its ship mission may
   be core, otherwise in the pickets (it still counts as a mission ship).
   Fewer than `mission` fails ("insufficient mission ships").
2. Ships whose `Escort` is 1 until `escorts`; fewer fails.
3. Ships whose `Picket` is 1 until `pickets` (counting pickets from step
   1); fewer fails.
4. Up to `fill_to` ships in all: more mission ships (core, else picket),
   then escort-capable ships as escorts, picket-capable as pickets, and
   last any ship whose `Core` is 1, whatever its mission. Running out of
   ships here is not a failure.

**The delay box (pass 140).** A ship in the reserve waits a number of
turns (ship `+8`) before it may join a task force again. Disbanding a
task force (`0x49a340`: order 79 at the sectors' turn, `0x49c460`;
landing, `0x49aef0`; an Antaran expedition's end, `0x463ce0`) sends each
ship of its three rings, last first (`0x499b90`), to the reserve (empire
slot 236) with a wait of `0x462490`: `5 x 70 / speed x sqrt(n)`, rounded
up, at most 10 and at least 2 (2 itself included), where `speed` is the
design's warp speed (`+0x90`) and `n` empire slot 206 (`0x67c8a0`, kept
at `+0xcf2`): how many systems of the empire's first sector pass the
system's slot 27, from slot 205. The original compares the speed with 70
and 700 and `n` with 0 and keeps neither result. In the samples every
empire has one sector, holding its systems. Slot 205 lists the systems it
gathers its fleets at (its capital's and those with a `MoblCent`), so `n` is
how many of those it has (row 9.4).

**One reserve (row 9.4).** The reserve is the empire's (`+0x29c`), not a
star's: a new task force takes ships from all of it and appears at any of
those gathering systems (`0x5a27d0`), a person's too. The port keeps a star
with each free ship, for its screens, and does not look at it when a task
force is formed. The empire's turn (slot 44,
`0x6736f0`) first counts every reserve ship's wait down by one
(`0x462470` with 1), then its ground pool's (`0x59f8b0`). The samples
agree: a scout of one system's empire shows 4 the turn it came out
(5 less the count) and one less each turn after. A ground unit waits 5
(`0x59f8d0`, the port's `REGROUP_TURNS`). Waiting ships are left out by
the task force builder (`0x5a11c0`, `0x5a2170`, `0x5a3190`) and the AI's
count of colony ships (`0x6274c0`). `moo3_sim::fleet::regroup_turns`,
`Ship::regroup`.

Adding a ship (`0x5a1a90`) fails for a ship in the delay box, a ship that
is not a star ship ("Only star ships can be in taskforces"), a ring its
mission does not allow, or a ring with no room: a ring has 12 slots, and
ships of one design share a slot. A failed add in steps 1 to 4 fails the
whole task force.

Transport task forces (mission 5) take another path (`0x5a3190`, pass
74), for the army the builder carries (`0x5a11c0`):

1. **Room for the army.** It fails when all the builder's ships together
   have less `TrpCap` than the army has units.
2. **Transports.** Ships of ship mission 7 with some `TrpCap` go in the
   core, from the last in the list back, until they carry the army. Too
   little room fails.
3. **The size.** It is the first `ShipNumbers` row whose `MaxShip` holds
   the transports plus its `Escorts` and `Pickets`. If no row does, it
   fails.
4. **Escorts and pickets.** Escort-capable ships fill the escorts, first
   in the list first, then picket-capable ones fill the pickets. Too few
   of either fails.

Ported as `fleet::build_transport`; `fleet::build` still gives `None`
for mission 5.

## Names and empty task forces

Read in the original's code (2026-12-24); QA saw both in play on turns 200 to
207 of a KLACKON game.

**A made name (`0x5a37b0`)** is "15  Col Det": how many places the empire's
first sector has for task forces (`+0x70`) before this one joins, a space, `*`
for a stealth one, a space, and the short words of its mission and size. Setting
the size, mission or stealth writes it (`0x5a1660`, `0x5a1760`, `0x5a1890`), so
does starting a builder without an army (`0x5a11c0(.., 1)`). All that computer
empires and the viceroy form goes through `0x5a2100` and is named so, right
before it is made: colony (`0x6274c0`), outpost (`0x627e30`), scouts
(`0x659fd0`), the military's (`0x62f240`), attack transports (`0x631b20`), the
New Orions' strikes (`0x638630`) and Antaran expeditions (`0x62d0a0`). New ones
take empty places first, so several can share a number. Other names
(`0x5a1900`) come from the SHIP TASK FORCE screen and the starting rows; a
garrison gets its own on landing. The port: `fleet::made_name`, always with the
English words, because names are in the state every machine must agree on.

**One with no ship left** goes in sector slot 70 (`0x6c3060`): for each task
force `0x49cb30` takes the dead ships out of its rings (`0x49bb90`,
`0x499b10`), and when all three are empty (`+0x75`) ends its order
(`0x49bfa0`), deletes it and leaves its place empty. Every empire runs it just
before the space battles (turn step 8) and in its own turn after the landings
(step 14, `0x6736f0`), and a spy's sabotage at once. So one lost in battle is
there through the bombardment and the ground battles and gone in the next turn.
No report tells of it. The port: `GameState::clear_lost_task_forces`, at the
same two points.

**One that lost what it was for.** `0x499b10` takes the dead ships out ring by
ring, each through `0x4998c0`. That ends a task force with an order (its
`+0x20` is not -1: any a computer or a viceroy gave, COLONY and OUTPOST; a route
alone is none) even if other ships live:

* a colony or outpost ship, when no living ship of it is either;
* a ship that carried troops, when no living one does. With others left the
  troops past their room are lost instead (`0x49ba50`).

`0x49a340` sends the living ships to the reserve and every unit aboard to the
pool, 5 turns to regroup, which its empire is told; no report tells of the task
force. The dead are not looked at while the others are counted, so an attack that
loses all its transports in one battle saves all its troops, and so does one that
loses every ship. Ported since protocol 56 (`Fleets::take_fallen`,
`GameState::end_spent_task_forces`): a battle notes its dead in `Fleets::fallen`
until the sectors clear their lists. A spy's sabotage goes by the same rule
(`Fleets::destroy_drawn`).

## Starting task forces (`0x6383b0`)

`StartingTaskForces` rows give a name, mission, size, stealth and count.
For each row, `count` times: start the builder at home, set stealth
(`0x5a1890`), size (`0x5a1660`) and mission (`0x5a1760`), build, and if
that works name the task force after the row (`0x5a1900`) and create it
(`0x5a27d0`). A row that cannot be built is skipped.

The shipped rows are one colony task force (mission 6, detachment) and two
scout task forces (mission 4, recon, detachment). A detachment is one ship,
so each empire starts with three one-ship task forces: the colony ship in
the core of one, each scout as the picket of another (scouts may not be
core).

## Travel

Ported in `crates/moo3-sim/src/travel.rs`.

**What a leg costs.** `StarLane.txt` `WarpSpeedMultipliers` is read as
fixed-point numbers (`0x6dced0`; the exe's defaults are 20, 1, 0.2 and
100). With `d` the straight-line distance between the stars, height
included (`0x6d4600`), and the game setting at `0x97a118` (1 in a new
game of the shipped version; read from a running copy):

| Way | Cost |
|---|---|
| warp lane (`tWarpLane` slot 19, `0x6dd1c0`) | `d x WarpLane x FudgeFactor / setting` (10 per parsec) |
| wormhole (`tWormHole` slot 19) | 1 |
| off road, with or without an off-road link (`0x6dd620`) | `d x Offroad x FudgeFactor / setting` (70 per parsec) |

`StarLaneInfo`'s `TravelCost` column is read into a table (`0x6dd240`)
that nothing else reads, so a lane's level does not change its cost.

**Speed.** A task force's speed (`0x49c9f0`) is its slowest ship's warp
speed (`0x49a890`, design `+0x90`, the fifth of the design file's cached
totals; the fourth, `+0x88`, is the speed inside a system), never below 1.
The starting colony ships and scouts have warp speed 85, so a lane of 20
to 30 parsecs takes 3 or 4 turns.

**Routes.** Order 64 adds a star to the end of a task force's route
(`tFlotilla` `+0x14`, `+0x18`), or clears it.

**Each turn.** Right after orders, each empire's update (`tEmpire` slot
78, `0x6777c0`) walks its sectors (`0x6b5270`), and each sector (slot 45,
`0x6c34a0`) moves its task forces (`0x49c8b0`):

1. At a star (`tStarSystemPosition` slot 2, `0x4029b0`): with no route,
   or a route whose first star is this one, it stays. Otherwise it sets
   off for the first star. It takes the lane if one links the two
   stars and is a warp lane or wormhole (a lane the empire has not found
   yet counts too), otherwise it goes off road. The star it set off for
   leaves the route.
2. On a lane (`tWarpLanePosition` slot 2, `0x402620`): it goes its speed
   further. Short of the end, its place is interpolated along the lane.
3. Reaching the star (`0x4020a0`), it stops there if another empire has a
   task force or a system ship there (system slots 83 and 87), unless a
   treaty is in force between the two (`0x5be1d0`). Planets do not stop it.
   Otherwise what is left of its move carries it on along the route the same
   turn.

The port does the same (plan 9.36), and moves task forces in id order.

## Colonizing

Ported in `crates/moo3-sim/src/colonize.rs`.

**Pods.** A design's colony pods are its `  Colony` tag total and its
outpost pods its ` Outpost` tag total (`0x49f2e0`, `0x49f330`, both
through `0x49ec80`): each item's value for the tag, times the item's
count; a `*` item multiplies the running total, others add; truncated.
The shipped colony ships carry one pod, the outpost ship one outpost.

**Orders.** Order 73 (`tFlotilla` case `0x49`, `0x49bf50`) stores a
mission kind at `+0x20` and a planet (star, orbit, moon flag) at `+0x24`.
Kind 1 means settle that planet. The port has it as `Colonize`.

**When.** At the end of the turn, each empire's update (slot 44,
`0x6736f0`) reaches each sector (slot 44, `0x6c2fc0`). A sector first runs
its planets' turn (growth, production), then each task force's
`0x49c6c0`: with kind 1, when it is at the planet's star, it lands
(`0x49aef0`) unless another empire's ships there keep it away. Those are
any task force at the star, and system ships (slots `0x15c` and `0x14c` of
that empire's part of the system). `0x5be280` asks which treaty the two
have: a full alliance (`0x17`) always lets it land, and a defensive one
(`0x16`) does unless only the other empire has a planet there. Anyone
else's ships stop it, at war or not. System ships that settle a planet of
their own system (`0x6dc090`) ask the same, but there only a full alliance
helps. The task force tries again each turn. Ported in pass 190
(`colonize::{kept_away, contested}`); before, every other empire's ships
stopped a landing, and a colony task force ignored system ships.

**Checked against the autosaves (5.11).** `tests/landing_compare.rs`
(ignored) lists each colony task force that has reached its free planet
while another empire's ships are at the star, and whether the planet was
settled in the port's turn and in the next save. A fresh decompile of
`0x49c6c0` reads as above: a task force of another empire at the star
(skipped when its `+0x2c` is set), not a full ally, and not a defensive
ally unless only it has a system there, keeps the landing off; so do
another empire's system ships. Over the longrun and backup saves there
are two such landings, and the rule itself agrees with both:

* Turn 46, star 14, orbit 5: empire 6 lands next to a task
  force of empire 5, with which it has a non-aggression pact (treaty 21,
  which does not let it land). In the original empire 5's task force has
  gone by the next save and the planet is settled; the port's computer
  keeps it there, so the port does not land. A difference in the
  computer's moves, not in the landing.
* Turn 56, star 90, orbit 2: empire 9 lands next to empire 7's colony
  task force, which is passing through. Both games move it on to a lane
  first, so both land: the colony ship is used up in each. In the
  original the planet is empty in the next save, while the port's
  colony lives (0.81 in its first region). What empties it is not
  traced.

The landing comes after the turn's moves in both, which agrees with the
second case.

**Forces that got away (protocol 98).** The port left out the `+0x2c` test: a
task force that retreated from this turn's battle still stood at the star when
the colony ships landed, and kept them off. In the original both functions skip
it. `0x6dc090` then still stops a system ship when the force is a defensive
ally's (`0x16`). From 19 games played on from one save in the original, colony
ships settled 99 planets that were bombed empty; the port, one turn from each
of those saves, settled 9 of them before and 58 since. The other 41 are not traced.

**Forces lost to the last ship (2026-12-30).** A task force wiped out in the turn's
battle stays in the empire's list until the next turn ("One with no ship left"
above), and in the port it still kept landings off. In the original it does not: in
the saves of five turns (h2_2 114 and 126, h1_5 106 and 111, h2_1 110 of the computer
games) colony ships settle beside one. Since network protocol 123 it keeps nobody
off (`PastRules::lost_keep_away`). After turn 80 of 13 games
the port, one turn from each save, now settles 278 planets, 269 before; the original 281.
It does not matter whose turn comes first: beside such a force of an empire
before the lander the original settled 15 planets of 16, beside one of an empire after it 17 of 18.
The landing's guard (`0x49c6c0`) does not look for ships itself; where the original takes such a force off the star was not traced.

**Landing (`0x49aef0`).** Nothing happens on a planet that is gone or
guarded by a monster (`ColonyFailedGuardianPlanet`) or that an empire
already owns (`ColonyFailedColonyExists`); the task force tries again next
turn. Otherwise every ship in the three rings, in order:

- with colony pods (`0x4627c0`): fails if the planet is owned by now;
  otherwise picks a region (`0x6ad900`) and adds
  `StartingPopulation[climate class][ColonyShip] x pods` there
  (`MilitaryAI.txt`, read by `0x686be0`; the class is the `0x6ca800`
  class for the planet of the people aboard, who are the ones put down:
  below). The ship is used up. The people are
  put down for the empire, but the planet stays without an owner until
  the ownership check (`0x69c8b0`) finds a whole unit of them there, the
  same turn on a good planet; on a poor one (0.35 to 0.8 a pod) it takes
  a second pod or growth, and further pods land beside the first. Before
  row 9.72 the port gave the planet at once, so such colonies were founded
  and lost again within a few turns.
  From a new game's first turn a colony ship sent to a planet of its own system
  so founds the colony on turn 2 at climate classes 0 to 3 (1.1 a pod), and about turns
  6 to 9 at class 4 (0.8), in both games ([plan](../plans/first-turns.md)).
  Each ship that lands is told, so a poor planet can have a landing line turns before its
  colony is founded and another when a second ship completes the unit; ships that land
  together count together ([plan](../plans/colony-landing-turn.md)).
- with outpost pods (`0x462bc0`): fails if the planet is owned or has
  its outpost already (planet `+0x1a8`); otherwise marks that region as
  the outpost and settles it with `StartingPopulation[class][OutpostShip]`
  (`0x6ad690`), whatever the pod count. The ship is used up. The planet
  stays unowned: the empire only holds the region, just as after a colony
  pod, and the ownership check gives it the planet once a whole unit of its
  people lives there. The mark (`+0x1a8`) is never cleared, so a planet
  takes one outpost ever, even after that one's people are gone. Planet
  slot `0x254` (`0x6ad7d0`) gives the holder of the marked region, and
  slot `0x25c` (`0x6ad800`) every empire with people on an unowned planet
  (the port's `Planet::outpost_of` and `Planet::settlers`, row 9.49). It
  is saved with the planet.
- with neither, it is noted.

**The people aboard.** Every ship has a race (`+0xa`) and a species
(`+0xb`), the last two bytes of its entry in a save. A built ship takes the
most numerous people of the planet that built it (`0x666e50`, planet slot
170, then `0x4622e0`), a starting ship its empire's own (`0x673140`). The
port: `Ship::people`, empty for the owner's own.

A region is picked (`0x6ad900`) among those not owned by another empire
and not holding another race, whose population for the race is below its
limit (region slot 15, `0x6bc420`). Among them the empire's scan of the
planet rates each region (planet slot `0x584`, then `vf4c`, `vf4`); the
best wins, the first on ties or without a rating. The rating is the
region's ecosystem (region slot 9, `0x6c1dc0`, field `+0x30`), so pods
land in the richest free region. Ported in pass 180; before, the port
took the first.
A population under 0.0008 is cleared (`0x6be030`).

Afterwards, if only ships without pods were there to note and no pod ship
failed, the commonest ship mission in the core ring (transports aside)
picks a garrison kind (`LRSS_Garrison` for 0 and 2, `SRSS` 1, `IF` 3,
`Carrier` 4, `Recon` 6). That becomes the task force's name (`+0x08`) and
its mission (`+0x60`, 0 to 4 in the order `LRSS`, `SRSS`, `IF`, `Carrier`,
`Recon`), and it guards the system (order 73 kind 2, `0x49bf50`).
Otherwise its mission ends (`0x49a340`): the ships go back to the empire
and the task force is marked finished (`+0x75`). The port does the same
(plan 9.36).

## Shipyards

Ported in `crates/moo3-sim/src/shipyard.rs` and `spending.rs`.

**Queues.** A colony (`0x6923c0`) has three build queues of `0x1c`
bytes, at colony `+0x18`, `+0x34` and `+0x50`, numbered 0, 1 and 2 by
their `+0x04` field. Planet slots 283, 285 and 284 return them. Queue 1
is the ship queue: only it (and ground units) takes batches
(`0x665200`). Planet spending (slot 45, `0x69be90`) pays colony `+0x18`
(the military queue, which the AI's ship orders use) from category 1,
`+0x34` (the planetary queue) from category 2 and `+0x50` (the
improvement queue) from category 3 (pass 98; see
[`economy-turn.md`](economy-turn.md), "Building economy areas").

**Ordering ships.** Order 61 edits a queue (planet case `0x3d`, through a
jump table to `0x666d00`). Adding builds an entry (`0x665140`): an id
(for ships the design index with type 1), a cost and a minimum number of
turns (`0x664a70`), and a count (1 to 10) in the high half of `+0x24`,
the placement (every ship item in the saves has `0x10000` there; the high
half of `+0x1c` is 0).
A ship costs design `+0xb0` (the last cached design total) plus the
owner's `mBuildAU` additions, times its `mBuildAU` multipliers, times a
third factor (planet `+0x28`, the Heavy Foot of Government,
[`economy-turn.md`](economy-turn.md)),
each step at least 0, truncated; a result of 0 falls back to the design's
cost, rounded. Ships take at least 1 turn. A batch of `n` costs `n` times
that, less `n` percent. The port's order is `BuildShips` (to the end of
the queue).

**Paying.** Category money for a queue with nothing in it is set aside.
The money of categories 1 to 3 buys build points from the planet's
industry (slot 181, colony `+0x130`, ledger `+0x60`) at `OverDriveProd`
prices (`0x6a12a0`, the same tiers as research; the level is the
`OverProd` additions, rounded), and the points are shared between the
queues in proportion to their money (`0x69b9c0`, largest remainders
first). The money comes off the planet's balance.

**Progress (`0x665470`).** From the front, while points are left, each
item gets a turn and takes what it still needs, less one point for each
turn it must still wait, at least 0 (two constants at `0x925244` and
`0x925248` that are 0). It finishes when it has had its turns and its
cost, and leaves the queue.

**Finished ships (`0x666e70`).** `count` ships of the design are made at
the planet: by hull kind, orbital ships at the planet, system ships in the
system, others among the empire's free ships there, waiting for a task
force.

The port keeps all three queues: ships and ground units share the
military queue (pass 98).

**Repeating** (5.10). A queue's byte at `+0x18` makes it repeat. When an
item finishes and leaves the queue (`0x665470`, through `0x667630` with
0), a repeating queue looks for it in what the planet can build
(`0x666650`: `0x666020`, `0x665b60`, `0x6653d0`) and, when it is there,
posts order 61 to add it again at the queue's end: for a ship
`0x6669f0` with the design and the count from `+0x24`'s high half, for
anything else `0x6667e0` with the item's id, type and placement. The
order is posted as the planet's owner and applied with the next orders.
An item dropped unbuilt (`0x667630` with 2) does not come back.

Only order 102 (`tPlanet` slot 1 case `0x66`) sets the byte, and only on
the military queue (planet slot 283, colony `+0x30`); planet slot 286
(`0x6af300`) reads it. A person's military build step (`0x6297a0`) leaves
a planet with a repeating military queue alone. The computer never sends
order 102; every queue in the saves in hand has the byte clear.

**In the port:** `Planet::repeat`, `Command::SetRepeat` (tag 91) and
`shipyard::repeat`. A finished ship or ground unit item of a repeating
planet is ordered again (`BuildShips` or `RecruitTroops`) right after the
turn's production, as its owner; a deleted design or a unit type no
longer known is refused. The save import reads the byte, and since this
change reads a ship batch's count from `+0x24`.

**Moving and taking out items** (2026-12-18). Order 61's queue code
(`0x666d00`, one per queue through the table at `0x92a3f8`) reads the
item's place, an action and a target. Action 1 is a move (`0x6673a0`):
target `0xff` takes the item out (`0x6675a0`, the port's `RemoveBuild`),
a target from 0 to 2 moves it there, and a larger target is refused, so
only the first three places can be asked for. The move walks the queue's
ring list from the front `to` steps (one more when the item moves back)
and splices the item in before the node it stops at; the list's end mark
counts as a step, so a target past the end of a short queue wraps, and a
move onto the item itself or the one after it does nothing. Any other
action adds an item, at a place from 0 to 2 (`0x667300`). The port's
`MoveBuild` (`shipyard::move_item`) keeps the walk; the planets screen
does not send it yet.

**Order 62** (`tPlanet` slot 1 case `0x3e`) is zoning (5.10,
2026-12-18). A colony keeps a list of area places (colony `+0x70` count,
`+0x74` entries of `0x10` bytes; planet slot `0x378`, `0x6ae7d0`, hands
out place `i`), two per region. An entry is a kind (`+0`, 0 none, 1 farm
to 7 recreation; spaceports are never zoned), a flag (`+4`, the owner
asked for it), a state (`+8`: 0 open, 1 queued, 2 built) and a region
(`+0xc`, `0xff` none). The save holds it (`0x60a020`: kind, flag, state,
region and one more byte, always 0 in the autosaves); in the long game's
autosaves 6 to 10 every flag is 0 and every queued area has a place.

The order reads the place, an action and its arguments; the flag is set
when the order's issuer field is 0, which is how a person's screen sends
it (the zoning panel, `tRecDEA`, `0x582d60`, passes 1 to the senders
`0x6adc50`, `0x6ae420`, `0x6ae150`, `0x6ae690`):

| Action | Planet slot | What it does |
|---|---|---|
| 0 | `0x34c`, `0x6adb80` | An open place takes a kind and a region (and the flag). Refused for a kind past 7, a place or a region past twice the regions (the region is checked against the places), or a place not open. |
| 1 | `0x35c`, `0x6ae2a0` | Sets the flag, then a new kind. Open: kind 0 also clears the region. Queued: the queued area of the old kind and region (type 2, code `0x020000RR`) takes the new kind (its cost stays) and, when asked, becomes the person's (`+0x20` 0); kind 0 empties the place and takes the area out. Built: refused. |
| 2 | `0x364`, `0x6ae030` | A place with a kind, not built, takes a region; an open one also the flag. For a queued one it looks for the area among type 0 items with code 1, which never matches (`original-bugs.md` row 80). |
| 3 | `0x370`, `0x6ae640` | Sets the state to anything. |

**Who uses the places.** The homeworld's starting areas are written in
as built places (slot 210, `0x6adab0`, from `0x4062d0`): region by region,
each general area in turn. When the governor queues an area (`0x64b5e0`,
from `0x64ab80`; `0x6964d0`, once read as a military area path, is never
called) it first lists
the open places of that kind the owner asked for (slot `0x380`,
`0x6ae880`). With none, it picks a region (`0x6517e0`: `0x651800` with
no list, where a region's two general slots also lose the places planned
for it and not built, region slot `0x7c` `0x6bc6e0` with its third
argument set), takes the first place with no kind (slot `0x384`,
`0x6ae9f0`) and sends order 62 three times: the kind, the region and
state 1; no region or no free place queues nothing. With a list it picks
among their regions only (`0x651800` with the list, the planned places
not counted) and sets the chosen place, or the first in the list when
none suits, to state 1; the area is then the person's (entry `+0x20` 0)
and goes to that region. The governor's spaceports skip all this
(`0x6517e0(8)`). The item's placement code is `0x020000RR`.

Each turn an area the queue reaches is checked (`0x64b7a0`; the governor
runs the same over its queue, `0x64ba60`): when its region cannot take
it any more (`0x651e70`: room not counting planned places, the
spaceport's technology and people, farms reaching the climate for the
region's people, [economy-turn.md](economy-turn.md)) it gets
the best region again (`0x6517e0`), or leaves the queue when there is
none (`0x667630` with 2). A finished area goes to its region through
the region's own add (AI planet slot 20, region slot 28), or, with no
room there, where `0x6517e0` says; then `0x667200` marks a place built:
for a person's item a queued asked-for place of its kind and region,
else the first queued place of its kind, whatever the region. An area
taken out of the queue (`0x6675a0` and `0x667630` with 2, through
`0x667450`) sets its queued place, matched by kind, region and the flag
being the person's, back to open with its kind and region (`0x6ae580`),
which loses a governor's place for good (row 81).

The port: `moo3_sim::zoning` (the list on `Planet::zones`, empty until
used; the four actions; `queue_area`, `recheck`, `mark_built`,
`unqueue`, `rebuild`), `Command::SetZone` (tag 85),
`BuildItem::region`, `improvements::pick_place`. `BuildArea` zones as the
governor does for both a person and the governor (the original's
screens send their own orders 61 and 62; their exact sequence is not
traced). Not ported: the order's signed kind (a kind below 0 passes the
original's check), the place the original's finish reports when a
re-check moved the area (it reports the old region; the port the new
one), and the governor's own pre-turn pass (`0x64ba60`), which the
queue's check stands for. What a planet that changes hands does to its
places is not traced.

## Design orders

A new design travels as order 54 (`tAICommandWithBuffer`, issued by
`0x49ee70`): the design serialized by `0x5f6cb0`, the same format as a
`.shp` file, cached totals included. The empire (`tEmpire` case `0x36`)
reads it with the stencil reader (`0x49f030`, `0x5f7130`), gives it the
next index (design `+0x6a`) and appends it. The game does not total the
design up again, so the client that drew it decides its figures, as in
the original. Order 52 (case `0x34`) frees design `a0` and leaves its
place empty, so the other designs keep their indexes.

The port's `AddDesign` takes the `.shp` bytes (parsed by
`moo3_data::ShipDesign::parse`) and `DeleteDesign` marks the design
deleted; a deleted design cannot be queued, and ships already built keep
it.

## Still open

- How the design screen totals a design (the nine cached totals); the
  simulation does not need it, since orders carry them.
- What the order 64 flag at `tFlotilla`
  `+0x2c` blocks.
- Colonizing, combat on arrival, and the shipyards that build new ships.
