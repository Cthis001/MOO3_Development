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
   (empire slot 218, `0x67c900`; read by the AI, not ported);
4. star slot 40 (`0x6d5d80`): walks the lanes out to a depth of 10
   through stars the empire knows, updating another pair of lane flags
   (lane `+0x10` and `+0x14`, used by route finding; not ported).

No code found sets a star's level to 0 or 1; 2 is the only level written.

**When.**

- A planet that changes hands (around `0x69d8b8`) has its new owner
  explore the system and see the planet at level 3 (planet slot 169).
  The starting homeworld goes through the same path.
- At the end of the turn, after the treasury, `0x403a10` runs every
  star's turn (slot 62, `0x6d4bf0`). Each task force in the system
  (star `+0x13c` list) explores it for its owner, unless a flag at
  flotilla `+0x2c` is set (the order 64 flag, not mapped).

## Lanes

A lane (vtable `0x92f77c`) keeps four bit sets of 32 empires:

| Field | Read / set | Meaning |
|---|---|---|
| `+0x08` | slots 4 / 5 | known: one end explored |
| `+0x0c` | slots 6 / 7 | both ends explored |
| `+0x10` | slots 8 / 9, cleared by 10 | route flag (star slot 40) |
| `+0x14` | slots 11 / 12 | route flag |

The port keeps the first two for star lanes and off-road links. Whether
wormholes are in a star's lane list is not checked; the port leaves them
out.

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

A surface view holds a region view per region (`0x6b2b10`); a level 3 or
perfect view holds region views of more detail (`0x6b2af0` for perfect).
What each view lets an empire read is the next step: the views override
the planet's own reads (each has 29 slots), and the port does not yet
filter what an empire's orders and AI may read.

## Still open

- What each view class hides (its overrides), and the moon and region
  views (`tMoonScanData`, `tRegionScanLvl3Data`, `tRegionScanPerfectData`).
- Scanner range: whether ships and planets see task forces in systems
  they have not explored (task force stealth, `tFlotilla` `+0x2c`).
- What espionage adds (the intelligence offices read planet slot 168 and
  353).
- Whether outposts claim a planet the same way.
