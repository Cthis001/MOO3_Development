# Handoff: ground combat picks count in 1.3 (row 10.15), 2026-12-31

## What this thread did

[Plan](../../plans/ground-picks-1.3.md), with each race's rating before and now. Network protocol 152.

* In a game of 1.3 a unit's `RaceTrait` row is its race's own `GndCombt` with its picks' added (`ground::race_trait`), for recruits and
  militia, a person's race and a computer's. Ratings of the races a player can choose go from 0 (Nommo, Imsaeis) to 8 (Ithkul), not 3 for all.
* The picks are those of the empire the unit's people come from, not of the empire that raises it, as with every other pick
  (`RaceRules::people`). Natives and the New Orions have none, so theirs stay.
* A game of the original's is as it was. 1.3 games begun on protocol 145 to 151 load by `PastRules::ground_picks_do_nothing`; units
  they have already keep the rating they were raised with.
* No screen had to change: the ground battle window, the scheduler and the computer's estimates all read the unit's own row.

## For the next 1.3 threads

* `GameState::ground_picks_count` asks edition and past rule. The planets' spending cannot see the state, so it is handed the answer
  (`SpendingFacts::ground_picks`), not through `RaceRules`, which a state loaded from a save would not have set yet.
* In moo3-data's made-up rules the race's first government option costs more than it has to spend. CUSTOMIZE picks it cannot pay for are
  dropped without a word, so a test of picks should check that they took: `vec![1, 0, 1]` is one it can pay for.

## Left, as leads

* Nothing of this row. Nothing in the game tells a player the rating itself, in either version.
