# Handoff: bombed, half-taken and orphaned planets in 1.3 (row 10.31), 2026-12-31

## What this thread did

[Plan](../../plans/recovering-planets-1.3.md), with the choices made where the original gives no answer (A to D there). Network protocol 166.

* In a game of 1.3 the five bombed turns run down on every planet, the ownership check goes by the whole planet whoever holds its
  first region, what is destroyed stops counting at once, a dead empire's regions all go back, and an empire settled over has
  nothing at the star any more (bugs 219, 214, 231, 168, 167).
* A game of the original's is as it was. 1.3 games begun on protocol 145 to 165 load by `PastRules::planets_never_recover`, and drop
  the old claims and marks they have on their next turn.
* No screen had to change: none repeats one of these rules.

## For the next 1.3 threads

* `GameState::planets_recover` asks edition and past rule for all five.
* **Ask `GameState::leaves`, not `PastRules::leaves`**, for what something destroyed leaves behind: in 1.3 that is nothing, so
  `Planet::ruins` stays empty there.
* `StarSystem::old_claims` is always empty in 1.3 once a turn is played.
* A test can play one start by both versions by setting `GameState::edition` on a copy
  (`crates/moo3-sim/tests/recovering_planets.rs`), and check that a 1.3 game of the build before equals the
  original's whole state, once 1.3's other rules are off too (`bare` there).
* What a planet is worth to the turn rules is the value its last turn left (protocol 160), in both versions. A planet bombed since still
  has its old value until its own turn comes, people and buildings alike: that is a memory, not a building that still counts. From
  that turn on a fallen area adds nothing.
* A half-taken planet that breaks away founds an empire as any other does, with the effects of what it knows (row 10.32).
* A seat of government that a spy mission destroys (row 10.12) is gone at once too: the missions ask `GameState::leaves` as battles do.

## Left, as leads

* Nothing of this row.
