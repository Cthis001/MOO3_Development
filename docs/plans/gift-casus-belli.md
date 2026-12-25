# Plan: whose casus belli falls after a gift (row 9.65)

Source: QA copy B, round 28 to 30, section 114. Voross IV given to the Devin
on KLACKON's turn 200: the original's Foreign Matrix shows the Devin's casus
belli at -200 on turn 201, the port's shows the player's, on turn 202.

## What the original's saves say (2026-12-24)

Seven saves with the gift (turns 201 to 209, three runs), sides read with
`Save::small_sections`:

* `CRLarges` on turn 201 is -664 on the **taker's** side and 0 on the giver's:
  10 off for a new message, twice the gift's 332 points off, 10 back at the end
  of the side's turn. It climbs 10 a turn after that (-654, -644, ...).
* A core reaction below -200 takes the difference off the same side's casus
  belli (`side_turn`), so the taker's falls to -200 at once and stays there.
* The port takes the points off the giver's side. The giver's side has had its
  turn by then (the lower id goes first), hence one turn late as well.
* The goodwill of PR 554 is right: the taker's `BaseCore` goes from -6 (turn
  201) to 3 (turn 202), with `+8` = 9 and `+0xa` = 1.

## Steps

1. Correct the test of a gift's reading so it expects the taker's side, with
   the figures of the saves; see it fail.
2. Take the points off the taker's side in `read_messages`.
3. On the PC: read `0x5bce20` once more for the side it names, and play
   KLACKON turn 200 with the gift for four turns against the saves.
4. Correct `diplomacy.md`, the plan row; `handoff.md`; PR; merge once Windows
   and Linux pass.

## Outcome (2026-12-24)

`0x5bce20` takes the points off the side that reads the message, as the saves
say. The first replay on the PC then gave -588 where the original has -664,
from two more differences, both fixed:

* **Lanes.** A planet's worth to the taker shrinks with the lanes to its
  nearest system. The original counts one it has lost (the Devin's at Hapi, 4
  lanes from Voross); the port went on to the nearest they own, 5 lanes away.
* **When.** The original works a given planet's worth out again as the gift is
  read; the port kept the figure from when it was sent.

KLACKON turn 200, Voross IV given to the Devin (casus belli: the player's, the
Devin's):

| Turn | Original | Port before | Port now |
|---|---|---|---|
| 201 | 20, -200; relation 200 | 17, 49; 200 | 13, -200; 200 |
| 202 | 30, -200; 196 | -200, 53; 192 | 38, -200; 191 |
| 203 | 29, -200; 171, treaties gone | -200, 54; 196 | 36, -200; 189 |
| 204 | 34, -200; 169, at war | -200, 55; 188, treaties kept | 40, -200; 149, at war |

The Devin's `CRLarges` is -666, the original's -664: their gross product in the
port is 0.2% low, and the planet's worth 44,316 for 44,246. `BaseCore` (-6,
then 3) is exact. The player's own casus belli and the turn war comes are dice;
the original's runs differ among themselves too. The war follows from the casus
belli: at -200 the Devin declare it within a few turns.

The test `a_given_planet_changes_the_takers_view_as_the_originals` checks turns
201 and 202 where the install has the turn-200 save.
