# Plan: a planet just conquered, in one of the original's saves (row 7.14)

QA, 2026-12-26 (build cc35d1f): the original's save of turn 203 (KLACKON), written
by the turn that conquered Pinell IV, opened in both games.

| | Original | Port |
|---|---|---|
| Unrest state | Subjugated | Unrest |
| Classifications | Newly Conquered, Frontier | Frontier, High Biodiversity |
| Area being built | Research, region 2, 39 turns | another |
| Tax Income | 56 | 69 |
| Production Points | 84 | 85 |
| ENVIRONMENT's rings | far right | on the planet's mark |

## Steps

1. Read what the save holds of the planet, and set it against 66 other saves of
   the original.
2. Find where each figure on the screen comes from, in the port and the original.
3. Fix each cause with a test; check on the real save on the PC.
4. Write up; merge on green Windows and Linux.

## What the save holds

* All seven regions are at Unrest2 (2). The planet's own state (`+0x14c`, the
  second byte of the save's `field_148`) is 5, Subjugated. This confirms what
  was only read in the program before
  ([conquered-planet-reports.md](conquered-planet-reports.md)). Of 27,702 owned
  planets in 67 saves it is the only one whose own state is not its worst
  region's.
* Colony `+0x78` is 203, `+0x7b` 1 (conquered), the classes still 2 and 14 as the
  loser had them, all three queues empty.
* The system's stored product (`+0x34`) is 0, though the planet's is 288: it was
  summed before the planet was handed over. The loser's still has the 288 in it.
  In 9,217 systems of an empire's in those saves the sum differs from the planets'
  only there and in 15 more; those looked into had just lost a planet.

## Causes and fixes

* **Unrest.** The port took the worst region's state. The planet's own is now kept for
  the turn it falls (`Standing::just_fallen`), from a save and from a conquest played
  in the port. No rule reads it.
* **Classifications.** The port showed the pair stored in the save. The original's
  panels work it out afresh; so does the port now (`main_screen::shown_classes`).
  The Planets tab's details still show the stored pair, as `0x4cb8f0` does.
* **Tax Income.** 69 counted the planet's 288 in its system's product. Now 56.
* **Rings.** They are those of the planet's most numerous people, not the owner's.
* **The area being built.** Which kind comes first is chance, and the port's dice are not
  the original's: of 30 draws from this save about 10 build research, always in
  region 2 as the original did; the save's own draw builds a mine. The port did judge
  regions by the owner's race, not by who lives there. That is
  corrected, with the original's double counting (network protocol 50,
  `PastRules::owners_judge_sites`).
* **Production Points.** Buying is the same. The 85 follows from the mine being queued;
  with research queued the port shows 84.
