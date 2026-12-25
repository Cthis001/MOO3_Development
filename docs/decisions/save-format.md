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
* A change to the simulation's rules makes the turns of earlier saves come out
  different. Such a save loads only while the simulation can still play by the
  earlier rule (`moo3_sim::PastRules`, since 2026-12-25): a turn that comes
  out different is tried by each of those, so a game begun in one build and
  carried on in the next loads too. The rules go
  back to 40ec0b2 (#553): a new game played on it or later loads. A game begun
  from an original save goes back only to 7d02dc3 (#563), which also changed how
  such a game starts. A game begun from an original save on a build that dropped
  the person's kept taxes and spending (to protocol 34) is started that way again
  (`SaveGame::replay_started`). Before 40ec0b2 a person's tax rates were set at another
  point of the turn, so those saves mostly stop. The builds from 40ec0b2 to
  7d02dc3 all have network protocol 22, so the number does not tell them apart.
* The file has a version number. Version 2 (plan 6.8) added the random
  events, the victories and the combat timer to the game's settings;
  version 1 files still load, with those at the settings every earlier
  game was played with (normal events, every victory, five-minute
  combats). The network protocol went to 2 with it.

## Orders of a turn not ended

A save made before END TURN also holds the orders given since the last turn
(`SaveGame::waiting`, version 20, 2026-12-25), as END TURN would have sent
them. They are not played on load: they wait again, and the screens show them
as before (`Session::keep`, `Session::view`). The original does an order at once
on the player's own game, so its saves hold what the order did.

* `Session::save` makes every save the client writes, and `Session::keep` takes
  every record a game starts from. A record put in `Session::record` by hand
  loses the waiting orders.
* In a network game a machine knows its own player's orders only, until
  everyone has committed to theirs. So a save holds the orders of the player who
  made it, and their issuer tells whose game it was: LOAD GAME opens on that
  empire (an older save opens on the first person's, the host's), and RESUME
  GAME seats the host there first.
* RESUME GAME gives the waiting orders to whoever takes that empire. Nobody
  else is sent them (`SaveGame::for_empire`). The other players give their orders
  for that turn again, unless they load their own save alone.
* A player who comes back into a running game (`Door`) gets the turns played; the
  orders they had not sent are gone with their client.
* When the host is lost in the middle of a turn, the game goes on alone from
  before that turn with its orders waiting (`Session::not_played`), so it can
  be saved whole.

## Network addresses

A save lists a network game's people, but not where they played from:
`Session::save` clears their addresses, so a save can be passed on. RESUME GAME puts in
those the players come from then. Saves written before 2026-12-25 still hold them until
saved again.

## When a rule changes

`crates/moo3-net/tests/saves/` keeps a save written by each build's rules,
`rules-N.moo3save` for network protocol N (`rules-22-40ec0b2.moo3save` is from
an earlier build with the same number). `crates/moo3-net/tests/saves.rs`
loads them all, and checks that today's build plays and writes the newest one
byte for byte. When it fails after a change you meant to make:

1. Raise `PROTOCOL` (`crates/moo3-net/src/lib.rs`). The handshake's build id
   names only the crate's version, which has never changed, so this number is all
   that keeps two builds with different rules from playing together. Raise
   `VERSION` (`save.rs`) as well when the bytes of a save changed.
2. Keep the rule as it was behind a new field of `PastRules`, and put it first in
   `PastRules::ALL`. An entry there is a whole build's rules: the entries of
   older builds need the new field set too. Not needed when every order an
   earlier build's screens could give still plays the same, as with protocol 24
   (orders to a task force formed the same turn).
3. `cargo test -p moo3-net --test saves -- --ignored` writes the new
   `rules-N.moo3save`. Never write over a kept one: it stands for saves
   players have.
4. When the earlier rule cannot be kept, delete the saves it breaks and say here
   which builds' saves stop loading.

The test's game is small and on made-up rules: a rule it never uses can still
change unseen, so a change to the turn's rules raises `PROTOCOL` even if the
test passes.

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
