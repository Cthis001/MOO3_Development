# Handoff: no difficulty bonus under auto-run (rows 9.100 and 7.8), 2026-12-29

## What this thread did

[Plan and findings](../../plans/auto-run-difficulty-modifiers.md).

* **On Medium and harder, a person's empire under auto-run no longer gets the computer players'
  `DifficultyModifiers`**, as in the original (`0x685450`): the local player's slot never does. Computer empires do, and so does the empire of a
  player who left a network game, from the turn the host hands it over. Easy games are as they were.
* The mark is `Empire::auto_run`, made by `StartGame::new_game` for a person whose empire starts as the computer's; gone
  once anyone is given the empire. Protocol 93, `rules-93.moo3save`. Auto-run games begun before keep the bonus.
* `SaveGame::replay_started` no longer plays a start again that is the same as one it has tried.

## For QA

* New Human game, Medium or harder, one computer player, auto-run to 50, in the port (a build of protocol 93 on) and the original: a few games each. Compare the player's
  empire at the end: production, population, planets, treasury, unrest. It should no longer be ahead of the original's as a group; one game alone proves nothing.
* The same on Easy: as before.
* A save made during auto-run with an earlier build still loads. Ctrl+2 during auto-run and the auto-run turn hand the empire over as before.
* A network game on Medium with two players, where one closes the game: the other plays on, and "reverting to AI" is told as before.

## Left

* Technology levels come out about 4% higher than the original's 50 turns on from its saves of turns 150 and 200.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* `tests/saves.rs` takes 8 minutes unoptimised: use `cargo test --release -p moo3-net --test saves`.
* In the original's player table 3 is a computer this machine runs and 4 one another machine runs, not a kind of person.
* The original's network machines disagree about the bonus once a player has dropped out (`original-bugs.md`); the port follows its host.
