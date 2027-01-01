# Handoff: fully built economy areas count in 1.3 (row 10.49), 2027-01-01

## What this thread did

[Plan, with the figures](../../plans/full-areas-1.3.md). Network protocol 158.

* In a game of 1.3 an economy area that holds every building of its kind the owner knows adds a point to what its planet is worth
  (`GameState::full_areas_count`, asked by `planet_value::Valuer`), when every area of the planet is built.
* A game of the original's is as it was: same hashes, same dice, same saves. 1.3 games begun on protocol 150 to 157 load by
  `PastRules::full_areas_idle`. Older ones had the points in both versions (`PastRules::full_areas_add_worth`).
* **It changes little.** From the same state and dice 65 of 12,229 choices of a planet to assault differ (0.5%), and no order to attack a star.
  Over 16 pairs of games to turn 200 attacks, planets taken, wars and empires left differ by no more than chance. A planet that gains has 4 to 9
  points on average, beside a value of 240 to 340.

## For the next 1.3 threads

* **Two past rules for one thing.** The points were on until protocol 149, off in both versions from 150, and are on again in 1.3. So
  `full_areas_count` asks an older field as well as its own. A rule that comes back needs both.
* **The kept 1.3 game** has one homeworld with every area full (`build_up` in `crates/moo3-net/tests/saves.rs`), of the fourth empire. So a test
  that plays it as an original game by a build up to protocol 149 has to leave those points out (`a_1_3_game_of_before_the_laws_acted_loads`).
* **To measure a 1.3 rule** without changing any code, play one state twice: `advance_by(&[], PastRules { the_field: true, ..Default::default() })`
  is the game without it. Take a clone each turn to see what the rule alone changes: two whole games drift apart by chance at once.

## Left, as leads

* The points are small because the original drops the fraction and never scales the sum. To make a built-up planet matter more would be a new
  rule, not this bug.
* 8% of the orders that differ with the rule are about research, which reads no planet's value itself. What moves them was not traced.

## Checked

All 247 older saves load, parity is at every floor with the same figures as main, and 57 planet screen tests pass
([details](../../plans/full-areas-1.3.md)).

## What QA can check

In a new game of 1.3, the ring round a planet's picture has a step for each 50 points of value. Finish the last building the empire knows in
every area of a planet whose areas are all built: its value goes up by one for each such area, so the ring moves only when the value was just under
a step. In a game of the original's nothing moves. Most planets show no difference, which is right.
