# Plan: the home planet's research points as a save opens (row 7.14)

QA (2026-12-29, build 97f82d0d) loaded saves of a game played in the original (Ithkul, Youcham VII under bombardment) in
both games. Before any turn was taken, Research Points on the home planet read 61 in one and 69 in the other at turn 52, and
61 and 76 at turn 58. The other saves agreed.

## Steps

1. Load turn 52 on the newest main and see which figure is the port's.
2. Load it with many other dice: is the original's figure among them, together with its expenses and its build queues?
3. Load the same save in the original, with its own dice and with others: does its figure move too, and to the same values?
4. If a figure cannot be reached by dice, trace the rule. If it can, write it down and change no code.

## Outcome (2026-12-29)

**Turn 52 is chance; no code changed.** The port shows 69, the original 61. As a loaded turn opens, the viceroy queues
improvements by dice and then shares the planet's money by what is queued. Research Points are what the research share buys
at that moment, so they follow the queue. Test tubes (47), industry (203) and production points (406) do not move.

| Turn | Queued as the turn opens | Research points | Expenses | Port, of 300 dice | Original |
|---|---|---|---|---|---|
| 52 | Deep Extraction Mining | **61** | **1068** | 56 | the save's own dice, and other dice 2, 3 and 4 |
| | a second area | 69 | 1084 or 1287 | 179 (92 of them 1287) | other dice 1 and 5 (69, 1084) |
| | Hydroponic Farms | 45 | 927 | 65 | not met |
| 59 | an area | **111** | **438** (483, 831) | 243 (215 with 438) | the save's own dice, and other dice 1 and 2 |
| | Hydroponic Farms | 88 | 333 | 57 | not met |

Bold: what the original shows with the save's own dice. In every row both games were seen in, points and expenses agree to
the last digit with the same item queued. With other dice the original itself shows the port's 69.

The bombardment has no part in it: it only leaves the planet with more to rebuild, so more for the dice to pick from.

**Turn 58 was not checked**: its save was not at hand. The figures (61 and 76) are of the same kind, but that is a guess.

The probe, the saves' figures and the scripts for the original are in `MOO3_RE/research89` (`research_probe.rs`,
`dice_patch.py`, `many.py`).
