# Handoff: back into a running game over LAN (row 4.12), 2026-12-25

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoff before
(keys behind questions) is in
[`docs/handoffs/keys-behind-questions/`](docs/handoffs/keys-behind-questions/handoff.md): its
"Left" still stands, as do the older handoffs it names.

## What this thread did

Plan: [`docs/plans/lan-rejoin.md`](docs/plans/lan-rejoin.md). What the original does:
[`ui-layouts.md`](docs/reverse-engineering/ui-layouts.md), "Multi-player setup" and "Chat in a
network game".

* `moo3_net::Listing` answers LAN searches from the lobby to the game's end; the `Door`
  owns it, and a new host opens its own. The list marks a running game `in play`.
* Made-up names (`Name1234`, `GAME1234`); the lobby numbers a name already taken. A
  player who is back gets the empire of their name, else the first free one.
* The chat panel never opens by itself: its tab blinks. Click or `` ` `` opens and shuts it;
  Escape does not.
* The setup screen's messages wrap; the host's names UDP 25711 for the LAN search.
* A resumed or rejoined game keeps the notes this player has seen, by their own saves.
* The others hear who left while they still wait in the turn. Saves no longer hold the
  players' network addresses; those written before this still do.
* No turn rule, state hash or `PROTOCOL` changed.

## Left

* The chat panel does not slide (a fifteenth of a second in the original).
* RESUME GAME in the original opens the LOAD GAME panel and takes the game's and the
  player's names from the save; the port lists the saves in the games box.
* A returning player is not told that the computer changed their taxes and spending.
* Two separate PCs, and the internet, are still to be tried.
