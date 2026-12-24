# Handoff: new games' seeds and treasury, autosaves, the empty SitRep, 2026-12-24

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoff before is
`git show f0f155c:handoff.md` (the galaxy map's drawing, 9.27). What it and the
ones it names list as left, next or for the next QA still stands.

## What this thread did

Branch `claude/project-thread-bll814`, with main `f0f155c` merged in. Plan and outcome:
[`docs/plans/new-game-seeds-autosave.md`](docs/plans/new-game-seeds-autosave.md).

* Every new game has its own galaxy: menu, QUICK GAME, New Game, hosted
  (`moo3_client::seeds`). `--seed N` gives N each time.
* A homeworld never has a special: the specials go down before the homeworlds,
  as the original's do. The finds in the home system are no longer in the
  first SitRep. One seed now makes another game than before.
* Autosaves (`0x4b1390`, row 8.12's Gap): `AutoSaveHistory` in the saves
  folder, every turn, the last five, listed by LOAD GAME and RESUME GAME.
* The SitRep opens by itself only with something to show.

## What is left

* A turn 1 treasury of thousands can still come up, more rarely: an abandoned
  colony on another planet of the home system pays at once. The original's code
  does that too, but no save of it shows one.
* After a load the original opens the SitRep when the save has reports; the port
  waits for its button.
* Nine tests of `moo3-sim/tests/original.rs` fail with `MOO3_INSTALL_DIR` set,
  before this work and after: the install's autosaves are now turns 196 to 200 of
  another game. CI has no install, so it does not see them.

## For the next QA

* Start several games in one run (QUICK GAME, New Game, a hosted lobby): other
  maps each time.
* Note any opening treasury over 1,000 AU, with the seed from the turn 1
  autosave, in the port **and** in the original.
* Play ten turns: five autosaves, LOAD GAME lists and loads them; a new game
  clears them. Over the network each machine has its own.
* Turns without news stay on the map, with Master's Notes on and off.
