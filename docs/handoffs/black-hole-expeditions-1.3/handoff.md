# Handoff: expeditions from a black hole arrive in 1.3 (row 10.27), 2026-12-31

## What this thread did

[Plan](../../plans/black-hole-expeditions-1.3.md), with every place that makes, reads or shows the countdown. Network protocol 153.

* In a game of 1.3 an Antaran expedition's countdown is at least 1 (`GameState::send_expedition`), so one sent from a black hole's own
  system arrives as that turn is played. A person's orders and the computer empires' both come through there.
* The star farthest from Orion, the other end an expedition can head for, had the same fault: from there the way is 0 turns long too.
  It is mended with it, for it is the same countdown.
* A game of the original's is as it was. 1.3 games begun on protocol 145 to 152 load by `PastRules::expeditions_may_start_at_zero`.
  An expedition lost in one of them before stays lost.
* No screen had to change: the Victory screen lists expeditions by phase and never shows the countdown. There is no order to recall one.

## For the next 1.3 threads

* The kept 1.3 game's empire has one more task force, at a star made a black hole (`force_at_hole` in `crates/moo3-net/tests/saves.rs`),
  which it sends away on turn 1.
* A test that needs a computer empire to send an expedition only has to give it many warships in reserve at home
  (`crates/moo3-sim/tests/black_hole_expeditions.rs`); no install is needed.

## Left, as leads

* Nothing of this row.
