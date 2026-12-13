# The New Orions and the Guardian (pass 55, first look)

Plan item 5.6. Nothing here is ported yet; this records what galaxy
creation does for them and what a port needs.

## The New Orions are empire 0

The original's empire slot 0 is the New Orions, a full `tEmpire`. Player
empires start at slot 1, which is why the port's empire `e` is the
original's slot `e + 1` (see `projects::trees`). What slot 0 gets:

* Seat 2 in the Orion Senate and the presidency at start, and their own
  `VoteParams` row (`senate.md`).
* Every Antaran field and the five Antaran technologies, known at once
  (`0x40a780`, called from `0x405260`: fields open with `0x55b6a0(0, 5)`,
  `AntarX01` to `AntarX05` made at state 3 with `0x55d3c0(0, tech, 3, 0)`,
  then every project of empire 0 not yet known completed, the fields
  opened again and `0x55d1d0(0)`). The same pass rolls each Antaran
  field's starting level for empire 0 (`rng[DAT_8f1414, DAT_8f1410 + 1]`
  on the game generator, through `0x55b4b0`).
* The eleven designs under `Ships/New Orions/` (species 19).
* `MaxOrionReserves` in `MilitaryAI.txt` (200, 500, no limit, no limit by
  difficulty): the most ships they may keep in reserve; the rest are
  scrapped.
* The "smackdown" (`tClearOrionSmackdownEvent`): their military's
  punishment of empires, which caused the v1.2 multiplayer desync.

## The Guardian (`0x404780`, after the senate seats)

If a design named `Guardian` exists (`0x49f070`, from `guardian.shp`), an
empire is made in slot 32 (`0x4adaf0(0x20, 3, 0x13, 0)`: kind 3, species
19), configured (slots `0x170`, `0x128`, `0x3d4`, `0x24`), and
`0x6c8710` runs on the five Antaran X systems:

1. In each system, the planets whose size (planet slot `0x55c`) is above
   5 are listed.
2. Among the systems that have any, `rng[0, n)` picks the one whose
   Guardian holds an artifact; that artifact is taken (`0x4648c0`, then
   `0x464d10(0xff, k)`).
3. In each such system a random big planet (`rng[0, count)`) gets a
   Guardian ship of the slot-32 empire (slot `0x168`), its position from
   the tables at `0x960070`, and a `tSpecGuardian` special (`0x6c5f80`,
   holding the artifact or `0xff`, with values from `0x95fff8` and
   `0x960020`, 1, 100 and 1). The ship's equipment is cleared and replaced
   by the special's one item.
4. The empire's byte `+0x68` is set to `0x20`.

Settling a planet a Guardian guards fails (`ColonyFailedGuardianPlanet`,
`0x49aef0`). Taking it hands over its artifact (`tSpecGuardian` slot 16,
`0x6c62b0`, then the Antaran win check `0x464dd0`). `OriGuardianCombat`
(`0x588ed0`) and the Guardian system defense ships (`0x525970`) are the
combat side.

## What a port needs

* An empire 0 that is no player's: ids shift by one, or the New Orions sit
  in the empire list under another id with a marker. Their home is the
  Orion star (`Galaxy::orion`).
* Planet specials (`tSpecAntaranX`, `tSpecGuardian`), for the artifacts
  on planets and the Guardian.
* Their military AI and the smackdown, with the rest of the AI (5.8).
