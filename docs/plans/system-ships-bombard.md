# Plan: Urna I is bombed every turn in the original (row 9.99)

In the saves played on from QA's `qaB70_empty_planet_t221.gam` the original leaves Urna I struck on every turn, and the port never does.

1. Read Urna I in those saves: how long since it was struck, its people, who is in the system.
2. Play the same turns in the port and find where the two part.
3. Read the original's rule, port it with the old rule kept (`PastRules`), protocol 108.
4. Set the bombardments of the long game against the original's again, and say what the other differences are.
5. Tests, parity floors, notes, handoff, merge on green.

## Outcome (2026-12-29)

A missing rule, not chance. The empire that owns five of Urna's planets has six **system ships** there. In a battle they are one
ordinary task force (`0x525970` gives them kind 1, `+0x1a`, and only takes away the retreat, `+0x1d`), so what they can drop counts in the
bombardment after it (`0x525c70`). The port chose the same planet and won the same battle, but summed up only real task forces, so it
bombed Urna I with a strength of 0.

| Urna I, 8 turns of the replays | Before | Now |
|---|---|---|
| Struck, as in the original | 0 | 8 |
| People left, the same to the last digit | 0 | 5 or 6 |

What the page of the bombardment phase lists as ships stays as it was: the original counts only task forces there (`0x479bf0`).

**The long game** (turns 30 to 100): still 70 stars and turns of 104. This explains none of the other 34, which are of two kinds. A
planet struck by a battle has 4 in the next save, for the count runs down after it; one struck by a revolt has 5.

* 29 are **revolts**, at Ching and Proxima, not bombardments. At Proxima the port has about as many as the original. At Ching it has
  fewer: 28 planets and turns with a revolt only in the original against 4 only in the port, so that is not chance. Not looked into.
* 5 are battles: Sol and Werawaug on turn 37, Proxima 46, Barnard 59, Ladon 95. Protocol 107 (which battles there are) changes none of
  them. It adds one at Ching II on turns 92 and 93, with the old rule for system ships as well as with the new.
