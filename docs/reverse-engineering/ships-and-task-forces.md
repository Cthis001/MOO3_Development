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

A flag at `0x97a10c` (set at run time, not traced) can stop ships for
some empires. The port gives every empire its ships.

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

The builder starts from the empire's free star ships at a place
(`0x5a11c0`). With the size's numbers `min`, `max`, `pickets`,
`escorts`, `mission`, and the empire's two size settings `a` and `b`
(empire `+0x210` and `+0x211`, each capped at 4; who sets them is not
traced):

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

Adding a ship (`0x5a1a90`) fails for a ship in the delay box, a ship that
is not a star ship ("Only star ships can be in taskforces"), a ring its
mission does not allow, or a ring with no room: a ring has 12 slots, and
ships of one design share a slot. A failed add in steps 1 to 4 fails the
whole task force. Transport task forces (mission 5) take another path
(`0x5a3190`, which also counts `TrpCap`); not ported yet.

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

## Still open

- The empire size settings (`+0x210`), the transport path (`0x5a3190`)
  and the run-time flag at `0x97a10c`.
- Movement on lanes and wormholes, task-force orders, colonizing, and the
  shipyards that build new ships.
