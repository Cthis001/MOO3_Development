# Handoff: spy missions and scandals count in 1.3 (rows 10.12 and 10.28), 2027-01-01

## What this thread did

[Plan, with our own choices and the figures](../../plans/spy-missions-1.3.md). Network protocol 161.

* In a game of 1.3 (`GameState::spies_count`) every spy mission has its effect, a scandal can name the spy's owner or a known enemy and costs what the
  tables say, the cover-up reads its own rows, a sum below 0 fails a check, fingered and operation points count 1.5 and 0.5, and a spy taken out
  of training gives back what was paid.
* A game of the original's is as it was: four games of 130 turns give the same saves, byte for byte, as main's build. 1.3 games begun on protocol 160 or
  before load by `PastRules::spies_fall_short`.
* What missions and scandals do is kept in `GameState::spy_effects` and put on the empire or planet in the ageing step, after the laws: before that step
  the original empties the list.

## For the next 1.3 threads

* **Row 10.30 (spaceports)** gives `CivilTrade` its effect by itself: its `SPortEff` is already on the target's list.
* **The one place for our scale:** `SOCIAL_STATE_PER_UNREST` and `LEGITIMACY_PER_UNREST` in `crates/moo3-sim/src/spies.rs`. A change is a new turn rule
  (protocol, past rule, kept saves).
* **The kept 1.3 game** has a spy ring (`spy_ring` in `crates/moo3-net/tests/saves.rs`): one scandal that names the owner, one mission that lasts, one
  recruit in training.
* **To see what a rule does in one turn**, play the same state twice, once with its effects dropped. Two whole games drift apart by chance at once.

## Left, as leads

* A grudge from a scandal never fades (the original's `BaseCore`), and averages 29 points by turn 160. No more wars than without it by then; longer games
  were not played.
* Almost half of all scandals are Major, by the original's tables.
* `ProductionSabotage` is weak (0.3% of industry), also by the tables.

## Checked

All tests pass: rules, data, headless, network, saves and the game window, with the 58 planet screen tests against the original's files. Parity is at
every floor. Four games of the original's, 130 turns each, give the same saves as main's build before protocol 159. The 247 older saves are
checked in one shared run with protocols 162 and 163, not by this thread.

## What QA can check

In a new game of 1.3, train spies and send them at a neighbour. Within some turns the situation report says that an empire accuses you of sending spies
into it, or that it blames you for attacks that were not yours, and its relation with you drops. Take a spy out of training a turn after ordering it: the money
back is a share of what was paid. In a game of the original's none of those reports come.
