# Handoff: the ordered share test asks for one dice (row 7.14), 2026-12-30

## What this thread did

[Plan and outcome](../../plans/ordered-share-test.md). A test only: no game code, no turn rule, no protocol number.

* `an_ordered_share_is_spent_and_kept_when_the_turn_is_played` failed on this PC since PR 819, by chance. It wanted 55.5k AU in the bank from
  every dice it passed on the way to 3777 Production Points, and PR 819 made it pass one that gives 55.6k.
* Now one dice must give both of the original's figures together. That the ordered 35% is spent and kept is checked on every dice played.
* It may try up to 40 dice instead of 8, and stops at the first that fits. Of 24 dice 5 fit, so 8 would miss about one time in seven after
  any change that shifts the dice; 40 about one in ten thousand.
* No other test in that file has this weakness. All 56 planet screen tests pass on this PC with the original's files.

## Left

* What the two threads before left: fewer planets for the computers from turn 100 on, in
  [its handoff](../warships-in-task-forces/handoff.md), and turn 92 at Ching, in
  [its handoff](../ching-even-battle/handoff.md).
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* GitHub has none of the original's files, so tests that need them pass there without checking anything. Run them on this PC with
  `MOO3_INSTALL_DIR` set.
* A test that compares a played turn with one figure of the original's must let the dice vary, and must not check the figure on each of them.
