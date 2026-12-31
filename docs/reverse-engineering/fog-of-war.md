# Fog of war

Plan item 3.10. What each empire knows of the galaxy. The port is
`crates/moo3-sim/src/fog.rs`. Addresses are in the GOG v1.25 `moo3.exe`.

The original has no visibility flag. Each object keeps, per empire, how
much that empire knows of it, and the interface reads the object through
a per-empire view.

## Stars

A star (vtable `0x92e948`) keeps a vector of exploration levels, one per
empire (star `+0x5c` count, `+0x60` data), `-1` by default
(`0x92e7ac`). Slot 51 (`0x6d5480`) reads it, `-1` past the end.

**Exploring** a system (slot 52, `0x6d7070`, empire and a flag that posts
the `ExpEntireSystem` message to a person) does nothing if the level is
already above 1. Otherwise it sets the level to 2 and:

1. raises each of the system's planets to at least a surface scan
   (planet slot 168, below);
2. for each lane from the star: if the empire already knows the lane
   (one end explored), marks both ends explored, else marks it known;
3. star slot 53 (`0x6d7230`): adds the star, and each neighbour across a
   lane that the empire has not explored, to a set the empire keeps
   (empire slot 218, `0x67c900`; the scouts' targets, which the port works
   out from the lanes and wormholes each turn, see [`ai.md`](ai.md) "Scouting");
4. star slot 40 (`0x6d5d80`): walks the lanes out to a depth of 10
   through stars the empire knows, updating another pair of lane flags
   (lane `+0x10` and `+0x14`: the enclosed lanes behind the border and
   threatened stars, see [`ai.md`](ai.md), "The two star lists"; ported in
   `local_defence.rs`).

No code found sets a star's level to 0 or 1; 2 is the only level written.

**When.**

- A planet that changes hands (around `0x69d8b8`) has its new owner
  explore the system and see the planet at level 3 (planet slot 169).
  The starting homeworld goes through the same path.
- A region that changes hands has its new holder explore the system
  (`0x6bcb82`), as does an empire's first object at a star (`0x6d786c`). So
  an outpost explores its star, though its planet stays unowned.
- At the end of the turn, after the treasury, `0x403a10` runs every
  star's turn (slot 62, `0x6d4bf0`). Each task force in the system
  (star `+0x13c` list) explores it for its owner, unless flotilla `+0x2c`
  is set: it got away from a battle and has not moved since
  (`TaskForce::blocked`). This is before people migrate and before the
  ownership check, so people of its own that a task force finds (a splinter
  colony, [`planet-specials.md`](planet-specials.md)) already migrate that
  turn and make the planet the empire's colony the same turn. The port
  explored after the ownership check until network protocol 134, and such a
  colony came a turn late.

## Lanes

A lane (vtable `0x92f77c`) keeps four bit sets of 32 empires:

| Field | Read / set | Meaning |
|---|---|---|
| `+0x08` | slots 4 / 5 | known: one end explored |
| `+0x0c` | slots 6 / 7 | both ends explored |
| `+0x10` | slots 8 / 9, cleared by 10 | enclosed (star slot 40) |
| `+0x14` | slots 11 / 12 | enclosed, with no other empire met |

The port keeps the first two for star lanes and off-road links. Wormholes
are in a star's lane list too (`ai.md`, "The two star lists"); the port
works out what is known of one from its two ends, which comes to the same.

## Planets

A planet keeps a vector of scan views by empire (planet `+0x150`
vector: `+0x154` count, `+0x158` data), padded with empty views. The
view classes and the level each returns (view slot 2):

| Class | Level | Port |
|---|---|---|
| `tPlanetScanNoData` | `-1` | `Scan::None` |
| `tPlanetScanLvl3Data` | 2 | `Scan::Surface` |
| `tPlanetScanLvl4Data` | 3 | `Scan::Full` |
| `tPlanetScanPerfectData` | 4 | not stored |

The perfect view is the all-seeing one, for empire `-1` (planet
`+0x1ac`); no empire holds it.

- Slot 353 (`0x6983d0`): an empire's view; past the end the vector is
  padded with empty views.
- Slot 167 (`0x698050`): raise one step. An empty view becomes a surface
  view; a surface view adds its next region view (slot 1 of the surface
  view, `0x6b2630`); other views stay.
- Slot 168 (`0x698200`): raise to a surface view with every region.
- Slot 169 (`0x698280`): replace with a level 3 view, and tell every
  empire.

A surface or level 3 view holds a region view per region (`0x6b2b10`);
the perfect view holds region views of more detail (`0x6b2af0`).

### What each view shows

Each view class has 29 slots. Most forward to the planet's `tPlanetBase`
part (planet `+0x60`, vtable `0x92a8a4`), whose fields sit at planet
`+0x60` plus the offset; the rest call the planet itself. An empty view
answers `-1` (or 0 for a count); a surface view answers `-1` for the
level 3 slots.

| View slot | Reads | Planet field | None | Surface | Level 3 |
|---|---|---|---|---|---|
| 3, 4, 7 | base `+0x04`, `+0x08`, the planet | position, the planet | yes | yes | yes |
| 5 | base slot 14 | year `+0x70` | yes | yes | yes |
| 8 | base slot 1 | region count | 0 | yes | yes |
| 9 | `+0x14` | owner | `-1` | yes | yes |
| 10 | base slot 5 (`0x6b1040`) | type, from `PlanetType` by temperature index `+0x79` and atmosphere `+0x7a` | `-1` | yes | yes |
| 11 | base slot 27 | minerals `+0x90` | `-1` | yes | yes |
| 12 | base slot 25 | biodiversity `+0x98` | `-1` | yes | yes |
| 13 | base slot 23 (`0x6b1430`) | climate class for a race | `-1` | yes | yes |
| 16 | base slot 18 | gravity `+0x94` | `-1` | yes | yes |
| 17, 18 | `0x6692e0`; planet slot 19 (`0x698d70`) | a region total | 1, `-1` | yes | yes |
| 14, 15 | base slots 21, 22 | fixed values `+0x80`, `+0x88` (the exact climate figures `PlanetType` rounds) | `-1` | `-1` | yes |
| 20 | planet slot 12 (`0x6b5420`) | the colony's own figure (`+0x20` object) | 0 | 0 | yes |
| 21, 22 | planet `+0x34`, `+0x38` | not mapped | `-1` | `-1` | yes |
| 23 | colony `+0x0c` (`0x6af230`) | not mapped | `-1` | `-1` | yes |
| 19 | region view `n` | regions | none | yes | yes |

The port's `fog::view` gives an empire the same three tiers: orbit and
year always; size, owner, minerals, biodiversity, gravity, atmosphere,
temperature index and each region's terrain and density from a surface
scan; the exact temperature and the colony (economy, budget, queues)
only at level 3. What the region views hide is not traced, so the region
fields are a guess at what the map needs.

## Sensor range

`MilitaryAI.txt` table `BaseSensorRange` (read by `0x686be0` into
`0x95c1b0` and `0x95c1b8`) gives the base distance an empire sees on the
galaxy screen outside combat: `PlanetarySensors` (32 in the shipped data)
and `ShipSensors` (18). The sheet's note says sensors make it better and
cloaking worse.

A planet's sensor (planet slot at `+0x4b8`, `0x6ad100`) returns a range
and a strength:

1. Range = `PlanetarySensors`, strength = 1.
2. If the planet has improvement 6 (planet slot at `+0x434`), or it holds
   an outpost and no owner, the strength becomes the `OffSensr` value of
   the owner's best sensor application it has (`Sensor_5` down to
   `Sensor_1`, tested with `0x55be00`, read with `0x55d730`).
3. Each ship at the planet (planet `+0x194` list) offers range
   `ShipSensors` and strength = its design's `OffSensr` total (1 without
   one, `0x4623a0`). A ship's pair replaces the planet's when
   `range / strength` is greater than the best so far, which starts at
   the planet's range (not divided). With the shipped numbers that never
   happens.

Nothing calls it. The one call through `+0x4b8` in the whole program
(`0x673a30`, in empire slot 77) is on an empire, where the slot is the
debt figure (`0x67b290`); the planet's slot sits at `0x92ac2c` and no
code reads that entry. The two table getters (`0x686950`, `0x686830`)
are called only from the planet's sensor. So the shipped game never uses
this sensor range.

## Task forces on the map

What decides which task forces an empire sees is another scan, `0x4a38f0`,
140 along the lanes and better with `OffSensr` ([`ai.md`](ai.md), "What an
empire sees"). It runs for all 32 empires as a turn ends, computers and
people alike, and sets their bits in each task force's `+0x1c`. The galaxy
map draws a task force when the player's bit is set (`0x5667b0` asks
`0x49e4f0`), so the port's map goes by `moo3_sim::sight` too
(`scene::seen_task_forces`). A fleet on its way shows only along a lane
with both ends explored, and only once a turn has ended since they were
(until network protocol 87 the port wanted one end, and drew fleets too
soon). Only four places ask `0x49e4f0`: the map, the computers' military
(`0x631dd0`), the setter itself (`0x49e520`) and star slot 60 (`0x6d7eb0`). FLEETS, the
system view's FORCES (`0x58b060`) and SitRep do not depend on it.

The star panel does not ask: it counts every task force at the star, whoever
sees it (`0x56fb15`). The port does the same (`main_screen::system_civs`;
original bug 118).

## Who reads all this (plan 9.37)

Every call to the star's level (slot 51) and to the planet's view (slot 353)
was read. The rules look at them only here:

| Where | What it asks |
|---|---|
| `0x6a81e0`, a planet's worth | a surface view or better, else 0 (`ai.rs`) |
| `0x6ad900`, the region a colony lands in | the views' density, for a lander that has explored the star anyway |
| `0x6d33f0`, `0x6d5f20`, star slots 38 to 50 | whether routes and walks may go on through a star |
| `0x65a0b0`, `0x6736f0` | scouts' targets, and whether a new empire may settle yet |
| `0x6b85b0` | migration between stars |
| `0x403f80` | what an intelligence agreement shares |

All are ported. No order checks what its empire knows, and the rest of the
computer's planning reads the whole state, as the port does. So "the AI sees
only what its empire knows" holds just as far as this table, and the port is
the same. Since only the two planet functions read a view, nothing reads the
moon views, or view slots 20 to 23: they need no port.

## Still open

- Nothing known. The intelligence offices' calls through `+0x2a0` and
  `+0x584` (planet slots 168 and 353) are on an empire and an office, not a
  planet, so espionage adds nothing here.
