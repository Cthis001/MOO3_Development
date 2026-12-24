# Saved games: replays, not snapshots

Status: Accepted (plan 7.1, 2026-12-13).

## Decision

A saved game is the start of the game and every turn's orders
(`moo3_net::SaveGame`, the format plan 4.6 made for network resyncs),
written to a `.moo3save` file. Loading builds the first state from the start
and plays the turns again.

## Why

* The simulation is deterministic, so playing the orders again gives the
  exact state. The save needs no encoding of the state, which is large and
  still changing with every plan item.
* The state hash after each turn is kept. A save made with another build or
  other rules stops loading at the first turn that comes out different, with
  a message, instead of going on into a wrong game.
* Saves are small: a game of computer empires adds a few bytes a turn.
* The same file can be sent to a network player to resume or repair a game.

## Costs

* Loading takes as long as playing the turns again. Today that is quick (50
  turns of a 50-star galaxy with eight computer empires load in about a
  second, from a 790-byte file), but the turn will get slower as the
  simulation fills in. If long games make loading slow, a snapshot of the
  state every so many turns can be added, with the replay kept to check it.
* A save from before a change to the simulation's rules does not load. The
  game is not released yet, so no save has to last across versions.
* The file has a version number. Version 2 (plan 6.8) added the random
  events, the victories and the combat timer to the game's settings;
  version 1 files still load, with those at the settings every earlier
  game was played with (normal events, every victory, five-minute
  combats). The network protocol went to 2 with it.

## Where

* `moo3_client::saves`: the folder (`MOO3_SAVE_DIR`, else `MOO3/Saves` in
  the user's application data), file names, listing, and the SAVE GAME and
  LOAD GAME panels.
* Each turn is saved by itself in `AutoSaveHistory` in that folder, the
  last five kept (`saves::autosave`,
  [`save-files.md`](../reverse-engineering/save-files.md)).
* The window's GAME MENU: Save Game and Load Game. `moo3-client --load NAME`
  opens a save by its name or path.
* `moo3-headless --save FILE` and `--load FILE`: a run can be saved and
  carried on, and it ends with the same hash as one straight run.
* Network games are saved the same way: every machine gets each turn's
  orders from the host (`TurnOrders`), so any player can save
  (`moo3_net::host_turn_played`, `client_turn_played`). RESUME GAME on
  the MULTI-PLAYER SETUP screen hosts a save again: it needs as many
  players as the save had, who take its people's empires in the order
  they join (the host first), and each is sent the save (`Resync`) to
  play again and check.
