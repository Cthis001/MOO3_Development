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

## Outcome (2026-12-25)

* Played one turn from each of the original's saves 30 to 99 and set beside the
  next save, every pair of living empires agrees on contact: 3,480 of 3,480
  (3,471 by the earlier rule, which made contact early in 9). All 11 first
  contacts come on the turn they do in the original.
* The nine cases looked at first (saves 55, 59, 60, 66, 67, 78, 79 twice, 81):
  all match now; six were a turn early.
* QA's save from protocol 36 loads to turn 30 with every hash the same, by the
  kept rule.
* No pair in those saves loses contact, so forgetting rests on the code alone.
* A landing test showed that the empires' order does not matter: a landing never
  gives the planet, the ownership check does, after every empire's contacts.
