# First contact as the original makes it

## Question

When do two empires meet, and does an attack make them meet? In a QA game the
player was attacked by an empire they had never met.

## Found

* **An attack never makes contact**, in the original or the port. Contact
  (`0x5bd720`) is made in three places only: each empire's turn (`0x67b3b0`),
  the Senate opening (`0x5c1000`) and an empire joining it (`0x5c0ed0`). An
  empire with no record of another is hostile to it (`0x5be180`).
* **Wormholes count as links.** `0x6db9c0` follows a star's one list of links
  and skips only those whose slot 15 says off-road. The port followed lanes
  alone.
* **Contact came one turn early.** `0x67b3b0` runs in each empire's turn, after
  its planets' turns and its landings. People migrate, and a planet gets its
  owner (`0x69c8b0`), later in the turn. The port looked at the owners after
  that.
* **Whom an empire sees is forgotten each turn** (slot 9, `0x672960`, clears
  `+0x6b4`). The port never forgot, so empires that drew apart stayed in contact.

## Steps

1. `mark_seen`: lanes and wormholes, two links, never off-road; clear first.
2. Run it and `make_contact` after the colony ships land, before migration.
3. Keep the earlier rule as `PastRules::contact_by_lanes`, raise `PROTOCOL`,
   write the new kept save.
4. Correct "Meeting other empires" in `docs/reverse-engineering/diplomacy.md`.

## Checks

* Unit tests: lane, wormhole and off-road links, at one and two steps; an
  outpost; forgetting. Each is also played by the earlier rule.
* Turn tests: a landing makes contact the turn after; a battle between unmet
  empires makes none; empires that draw apart lose contact.
* The original's autosaves: the turn each new pair met.
* Kept saves and QA's save load with the same hashes; original-save tests; fmt,
  clippy, workspace tests.
