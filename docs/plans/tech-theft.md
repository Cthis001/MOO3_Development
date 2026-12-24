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

## Measured (KLACKON turn 200 save, `spy_missions`)

* One turn, 80 seeds: 65 thefts, 16 of them from KLACKON, each told once to each side.
* Ten turns, 20 seeds: 163 thefts, 27 from KLACKON (1.35 a game).
* The save's own dice, no orders: the first theft from KLACKON comes on turn 208, then 209,
  on main as well. A QA game that stops before that sees none.
* Spies after turns 1 to 5, port (20 games) against the original's saves of one game: at home
  28.6 and 28.6, in the field 8.2 and 9.6, in prison 2.9 and 3.6, in the field in KLACKON 0.6
  and 2.2. The last is not explained: no other 64 port games reached the original's count,
  yet the sending rule (`0x623180`) reads the same but for dead empires, now left out.
