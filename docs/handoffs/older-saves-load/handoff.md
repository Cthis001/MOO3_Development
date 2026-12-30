# Handoff: saves of older builds load again (row 7.1), 2026-12-30

## What this thread did

[Plan and outcome](../../plans/older-saves-load.md). No rule of today's game changed, so the network protocol stays 111.

* PSILON turn 52 and QA's `dea_t201` were refused since PRs 798 and 804 or 805. Two causes, both in how old rules are kept:
  a battle by the rules until protocol 49 rolled its dice twice, and a game's opening orders went by today's rules
  instead of those of the build that began it.
* PSILON turn 53 was not a second break: its stored state cannot be read after PR 799, so it plays every turn, as designed.
* A refused save now names the turn where it really stops. It said turn 1 whatever the turn was.
* New kept file `crates/moo3-net/tests/saves/past-battles.txt`: what a game full of battles comes to by every build's rules.
  The kept saves had no space battle, so nothing caught the first cause.

## For whoever changes a rule next

* A new entry of `PastRules::ALL` needs its line in `past-battles.txt`: `cargo test -p moo3-net --test saves -- --ignored` adds
  it along with `rules-N.moo3save`. It never changes a line. The test fails until it is there.
* An old rule must be whole: no extra dice, no extra look, under the old flag.
* Load a few of QA's old saves in the new build before merging a change to the turn's rules.

## Left

* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* The state's hash counts every random number drawn, so one draw too many refuses a save with nothing else different.
* A save that loads by its stored state says nothing about its older turns: the next change of the state's layout plays them.
* Run a new guard on the faulty code too: this one passed there at first, as its ships had no hull and so no strength, and the
  computer rolls for no target then.
* QA adds saves while you test. Name copies by content, not by their place in a list.
