# Handoff: an early budget that stood still (row 7.4), 2027-01-01

## What this thread did

[Plan and figures](../../plans/early-budget.md). Network protocol 162 (160 and 161 are other threads').

* The original clears the tribute paid and received each turn (`0x672960`); the port added them up. A tribute of 5 AU cost 225 by
  turn 60, and was paid on after it ended. `GameState::diplomacy_turn` clears them now, in games of the original's.
* Games begun before load by `PastRules::tribute_never_cleared`.
* 1.3 has its own rule (row 10.7) and never reads the two figures: a test plays both rules to the same hash.
* Bug 92 of `original-bugs.md` said that tribute adds up in the original. It does not; that the receiver gets nothing stands.

## Left, as leads

* The one game seen has five jumps of gross product in turns 15 to 60 where the port's dice average three. Not explained, not shown to be
  a rule: count them in more of the original's early games with a save every turn.

## Traps

* The original's treasury on turn 60 of this game is 789, not 700 as QA first noted: its picture (`t60/s60/o_Fin.png`) and the save both say so.
* `+0x340` in a save is this turn's tribute, item 7 the one paid before: a turn behind.
* One turn from a save hides a figure that should be cleared. Play on for several turns as well (`play_on` in `MOO3_RE/early_budget/zz_early.rs`).
* The 247 older real saves, the client's planet screens, parity and the original-save tests ran once for protocols 161 to 163 together, on the
  branch of 163, which holds this change. They passed.
