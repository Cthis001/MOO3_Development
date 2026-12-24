# Spies steal technology: why QA saw no theft

Source: QA copy B, round 18 (2026-12-24, section 95), port 1a4dda2, KLACKON turn 200.
Row 9.93.

## What is wrong, and why

The rule was there and spies do steal (pass 136). Two things hid it:

1. The thief was never told. `0x680e00` was read the wrong way round (original bug 24, now
   withdrawn): `StealTechS` does go to the spy's owner, with the technology and the victim.
   Instead the port told the thief of a finished research project (`TechProjectComplete`),
   which the original does not. So a person's own thefts looked like research.
2. The port plays the same turn from the same save and orders, as the original does after a
   fresh start. QA's 22 reports were a few games, not 22 tries.

Found beside it: the lottery of missions (and of a new spy's talents and skills) clears its
0.2 threshold in the original; the port kept it and could leave out skills with few balls.

## Steps

1. A measuring test, `spy_missions` in `autosave_compare.rs`: thefts over many dice from
   the original's turn 200 save.
2. Failing tests, then the fix: `StealTechS` to the thief when something was taken, no
   project report for a theft, no threshold in those lotteries.
3. Measure again; correct `spies.md` and original bug 24; plan row, handoff, PR, merge
   once Windows and Linux pass.
