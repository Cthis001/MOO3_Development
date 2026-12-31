# The New Orions and the Guardian (passes 55 and 57)

Plan item 5.6. Pass 55 recorded what galaxy creation does for them; pass
57 made the New Orions the port's empire 0 (see "In the port" below).
The Guardian is ported too (`moo3_sim::guardian`; see
[planet-specials.md](planet-specials.md)).

## The New Orions are empire 0

The original's empire slot 0 is the New Orions, a full `tEmpire`. Player
empires start at slot 1. What slot 0 gets:

* Seat 2 in the Orion Senate and the presidency at start, and their own
  `VoteParams` row (`senate.md`).
* The five Antaran technologies, known at once
  (`0x40a780`, called from `0x405260`: fields open with `0x55b6a0(0, 5)`,
  `AntarX01` to `AntarX05` made at state 3 with `0x55d3c0(0, tech, 3, 0)`,
  then every project of empire 0 not yet known completed, the fields
  opened again and `0x55d1d0(0)`).
* Before that, the same pass rolls a starting level for each of empire
  0's fields, in the fields' map order (`rng_range(5, 16)`, from
  `DAT_8f1414` = 5 and `DAT_8f1410` = 15, on the game generator): the
  field's level (`+0x10`) is set to it, its points so far (`+0x18`) to
  the level's cost (`0x55b4b0`) and its points needed (`+0x14`) to the
  next level's cost. These are the bare costs, not the running totals a
  field keeps as it climbs, so the first level it climbs costs only the
  difference. (A field with no rule takes another path, which never
  happens with the shipped data.) The higher levels open more projects,
  and all of them are completed.
* The eleven designs under `Ships/New Orions/` (species 19).
* `MaxOrionReserves` in `MilitaryAI.txt` (200, 500, no limit, no limit by
  difficulty, `0x686ad0`; 0 past difficulty 3): the most ships they may
  keep in reserve; the rest are scrapped. `0x639640` (from the military's
  turn, empire 0 only) takes the count of free ships (empire slot
  `0x208`) less the limit, and for each ship over scraps one (slot
  `0x3bc`): of the free ships (slot `0x3ac`), not gone and not held
  (slot `0x3c4`), the one with the lowest design number outside the
  range of designs the New Orions were set up with (`0x686af0`, set by
  the empire set-up `0x672d40`: the first design it added to the last).
  If there is none, it stops. Of one design it takes the last on the
  empire's list. Each pays half its price as any scrapped ship does,
  unless a new task force took it that same turn; then it stays. They
  design and build ships of their own, so in a game at Easy or Medium
  this pays them from about turn 90 on. Ported since protocol 75
  (`military_ai::spare_reserves`). In the long game (Easy) they had 201
  ready ships at turn 88 and scrapped 1; in the Klackon game 204, 206,
  208 and 216 at turns 196, 200, 201 and 204, and marked 4, 6, 8 and 16.
  The range of starting designs is not in a save, so after one is loaded
  the original scraps those too, which the port does not
  ([original-bugs.md](../original-bugs.md), 205). So their treasury falls short of a
  loaded game's ([figures](../plans/orions-late-treasury.md)).
* The "smackdown" (`tClearOrionSmackdownEvent`): their military's
  punishment of empires, which caused the v1.2 multiplayer desync.

## The Guardian (`0x404780`, after the senate seats)

If a design named `Guardian` exists (`0x49f070`, from `guardian.shp`), an
empire is made in slot 32 (`0x4adaf0(0x20, 3, 0x13, 0)`: kind 3, species
19), configured (slots `0x170`, `0x128`, `0x3d4`, `0x24`), and
`0x6c8710` runs on the five Antaran X systems:

1. In each system, the planets with more than 5 regions (planet slot
   `0x55c`) are listed.
2. Among the systems that have any, `rng[0, n)` picks the one whose
   Guardian holds an artifact; that artifact is taken (`0x4648c0`, then
   `0x464d10(0xff, k)`).
3. In each such system a random big planet (`rng[0, count)`) is taken by
   the slot-32 empire (slot `0x168`), gets the climate of the species in
   the never-filled table at `0x960070` (species 0), loses its specials to
   a `tSpecGuardian` (`0x6c5f80`, holding the artifact or `0xff`), and a
   Guardian ship is put at its star; the system is renamed.
4. The empire's byte `+0x68` is set to `0x20`.

The details, and what the port does, are in
[planet-specials.md](planet-specials.md) (the Guardian).

Settling a planet a Guardian guards fails (`ColonyFailedGuardianPlanet`,
`0x49aef0`). Taking it hands over its artifact (`tSpecGuardian` slot 16,
`0x6c62b0`, then the Antaran win check `0x464dd0`). The Guardian's ship
is a system ship: a star's system ships form a "Guardian" or "System
Defense Ships" pseudo task force (`0x46bd90`, `0x525970`), and
`OriGuardianCombat` (`0x588ed0`) is their model name for empire 0 or 32.

## Game creation order (`0x4c62d0`)

1. `Elder Civilizations`: `0x4adaf0(0, 3, 0x13, 0, ...)` makes empire 0,
   species 19 race 0, named from `RACENORI`.
2. The players: the lobby's, or for a quick start `0x63fec0` fills slots
   `32 - n` to 31 with random races.
3. Every slot's tech tree (`0x55a610(0x20)`, then each empire's fields
   and projects).
4. The galaxy (`0x405260`): empire 0's homeworld at Orion through the same
   path as a player's (`0x406180`, `0x4106b0`, `0x4116c0`, `0x4062d0`),
   the system named `Orion`; then seat 2 (`0x5c0ed0(0, 2)`) and
   `0x40a780`, so their home's buildings go by what they knew before they were given
   their technologies (below); then the players' seats (a member when the start is inner,
   by the race's `+5` byte or a coin when it is either) and homes.
5. Each empire's start (`+0x128`, `+0x7c`), the senate (`0x5c1000`, which
   also makes empire 0 president), the power snapshot.

## In the port (pass 57)

* `GameState::with_empires` puts the New Orions at id 0 (`NEW_ORIONS`)
  whenever the game has players; the players follow from 1 in setup
  order. They are AI-controlled, named "New Orions", race `ELDER_RACE`
  (looked up by species 19, race 0), with home `Galaxy::orion`, so their
  Elder homeworld is placed like any other.
* Seat 2 and the presidency (`Senate::seat_new_orions`), voting with their
  own `VoteParams`; lifting a reduction brings them back to seat 2. Their
  presidency is no diplomatic win.
* `0x40a780`'s technologies: the five Antaran technologies and then every
  project they have are known at once (`projects::know`). Knowing them is
  no Antaran win: the original checks when a technology is learned.
* Their home's buildings (`0x40a540`, 2026-12-27): the Elder table lists nearly every building,
  but `0x6645e0` finds the fields at their starting levels and no Antaran field, so
  only `BscSysMd` and `SWLEMMod` are built, beside the two seats. All ten of the
  original's first autosaves looked at agree. The port went by the technologies given
  after, and built them all, until network protocol 58.
* Multiplayer: lobby and soak seats map client `c` to empire `c + 1`.

* Their fields' starting levels, rolled as above on the galaxy's
  stream, before the projects open.

Added since: their designs and starting ships, from the species 19 rows
of `StartShips.txt` (`FleetRules::start_rows`, `fleet.rs`); their AI
(plan 5.8, `ai.rs`, `military_ai.rs`), with the smackdown, their
punishment strike on an empire (`military_ai::smackdown`,
`bombardment::Place::strike`); and
the Guardian with the planet specials (`moo3_sim::guardian`,
`moo3_sim::specials`, `tSpecAntaranX` in `antarans.rs`). The reserve cap
is `military_ai::spare_reserves`.
