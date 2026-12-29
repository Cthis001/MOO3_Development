# Plan: build queues just after loading early original saves (row 7.14)

QA (2026-12-28, build 97f82d0d) loaded the original's own saves in both games:

| Save | Figure | Original | Port |
|---|---|---|---|
| Evon turn 5 | top bar, production | 72 | 160 |
| | Colony Ship on the home planet | 42 turns | 74 |
| Evon, one turn on | top bar, production | 103 | 27 |
| | Colony Ship | 9 turns | 36 |
| Ithkul turn 5 | area in progress | Government, 3 turns | Mining |
| | production points / expenses | 140 / 307 | 90 / 226 |
| | Colony Ship | 26 turns | 22 |
| Ithkul turn 4 | second Industry area | 3 turns | 1 |
| Evon turn 1 | top bar, production (planet's line: 47 in both) | 47 | 48 |

## Steps

1. Print what is queued and in progress in each save as written, and after the port opens the turn.
2. Load each save with many other dice: are the original's figures among the results, all together?
3. For what no dice give, read the original's code and find where the port leaves it.
4. Look at the 47 against 48 by itself: how each game rounds and adds up the top bar's number.
5. If a rule is wrong: a failing test, the change, `driver.sh parity`, protocol 87. If chance: write it down only.

## Outcome (2026-12-28)

**The turn 5 differences are chance; the other two were faults of the display, now mended.** No turn rule changed, so the
network protocol stays as it is.

* **Turn 5, both races: chance.** As a loaded turn opens, the viceroy queues one more area, and its dice pick the kind. The
  save has neither area in it. Each save was opened in the port with 60 different dice:

  | Save | Second area | Dice | Top bar | Colony Ship | A turn later |
  |---|---|---|---|---|---|
  | Evon | Mine (50 points) | 20 of 60 | **72** | **42 turns** | **103**, **9 turns** |
  | | Industry (150) | 40 of 60 | 160 | 74 | 27, 36 (38 with 2 of them) |
  | Ithkul | Government (100) | 20 of 60 | **140**, expenses **307** | **26 turns** | |
  | | Mine (50) | 38 of 60 | 90, 226 | 22 | |
  | | another kind (150) | 2 of 60 | 190, 471 | 30 | |

  Bold: the original's figures, all of them together each time. The other rows hold what QA saw in the port.
* **Ithkul turn 4, 3 turns against 1: a fault.** Two Industry areas are queued for the same region. The port gave both lines
  the first one's turns; the original strikes out each entry a line has taken. The queue itself was right. That explains
  other turns on queued second areas wherever both are of one kind in one region.
* **Evon turn 1, 47 against 48: a fault.** The home planet makes 47.78 industry. The top bar rounded it; the original cuts
  each planet's industry (`0x699570`) and rounds only food and minerals. With it the later Evon saves read as the
  original's too: 113, 122, 135 and 145 on turns 20, 25, 30 and 35 (before: 113, 123, 137, 147).

The probe and the saves are in `MOO3_RE/queue87` (`queue_probe.rs`, and `dice_patch.py` for the other dice).
