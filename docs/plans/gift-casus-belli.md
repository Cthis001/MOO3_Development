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
