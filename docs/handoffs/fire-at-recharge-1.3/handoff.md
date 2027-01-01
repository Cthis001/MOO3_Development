# Handoff: weapons fire as soon as they have recharged in 1.3 (row 10.6), 2027-01-01

## What this thread did

[Plan, with the rules and the figures](../../plans/fire-at-recharge-1.3.md). Network protocol 171.

* In a game of 1.3 every weapon in a space battle, a fighter's too, fires as soon as it has recharged. `GameState::firing` says which
  way a game fights; the constant `tactics::FIRING` is gone.
* Three gaps in the old switch are closed: a gun out of reach no longer holds up the others, the first shot comes with the first
  target, and fighters are off the ticks.
* Measured on the long game's battles, two battles from a save of turn 202 and 24 whole games: who wins does not change more than by
  chance, battles are about 4% shorter. A turn with very large battles takes some 5 to 20% longer, an ordinary one the same.
* A game of the original's is as it was: same hashes, same dice. Earlier 1.3 games load by `PastRules::fires_on_ticks`.

## For rows 10.8, 10.11 and 10.35

* `crates/moo3-sim/tests/recharge_battles.rs` measures battles by two sets of rules on the same dice, with a third column for what chance
  alone does. Change `rules` there for another rule.
* `BattleRecord::fought` has a battle's length, volleys, planets beaten and bases lost, for measuring. No rule reads it.
* `a_game_of_1_3_with_battles_on_ticks_loads` in `crates/moo3-net/tests/saves.rs` is the only kept 1.3 game with space battles.
  Put today's hashes there before changing one of their rules.

## Checks

One run on `c7557c61` stands for protocol 171 (2027-01-01). What main added since is the client's ambassador texts only.

| Check | Result |
|---|---|
| 77 older saves of 1.3 | 77 load, each with the last turn and state hash of `go13.tsv` |
| 247 older saves, all of the original's rules | 247 load, each with the turn and state hash of the builds before |
| `driver.sh parity` | 6 of 6, every set of saves compared, no floor missed |
| `driver.sh saves-tests` | 46 pass. Seven comparisons in them were skipped: six of their saves are not in the install's folder |
| planet screen tests | 58 pass |

Loading a save with a stored state plays its last turn only.

## What QA can check

* In a new game of 1.3, watch a battle: each ship's beams come at an even beat (most guns 2.5 seconds, point defense a little under 2), no longer
  in bursts a second or two apart. The pictures of the shots are still only some of those fired (row 10.36).
* A battle still opens with one to one and a half seconds without fire from planets and ships without orders. Not a fault: that is the choice
  of the first target.
* Fighters near their target fire at an even beat, all of a wing together.
* In a game of the original's nothing changes.
