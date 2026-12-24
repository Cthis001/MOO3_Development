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
* Follow-up (QA on 5de48fd, turns 201 to 214, every battle ceded: no theft). Ceding shifts
  the dice, so the thefts of turns 208 and 209 need not come. Over 73 pairs of original
  saves (turns 30 to 100 and 196 to 200, `spy_fates`), of 271 turns a computer's spy spent in
  the field the original has 203 still there, 43 gone and 25 in prison; the port gives 202.0,
  40.6 and 28.5. Spies sent end in the field 72 times against 65.5. From each save of turns
  200 to 205 the port sends spies of the same places (`spy_moves`), and KLACKON loses a
  technology in 16 to 50 of 100 turns.
* So the original's five saves of turns 201 to 205, with 2.2 spies in the field in KLACKON
  a turn, and its three thefts on turn 204 are most likely a lucky stretch, not another rule.
  Every step of the dice was read again against the exe; one difference, two checks whose
  compare has no sign, never came up in these saves and is now as the original's.
