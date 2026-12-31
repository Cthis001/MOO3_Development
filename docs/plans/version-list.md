# Plan: choose original or 1.3 on the home screen (row 10.0)

cthis (2026-12-31): "Need to make a drop down menu on the home screen from the version number. Here the
player will toggle playing original or 1.3."

This row makes the list and the switch behind it. It changes no rule: rows 10.1 to 10.6 do, each asking the switch.
Until the first of them is in, a 1.3 game plays as the original's.

## What it does

* The version at the foot of the main menu is a drop-down box with two lines, original and 1.3. The original is
  picked until the player picks 1.3; the pick is remembered (`gameVersion` in `Settings.ini`).
* The pick counts for **new** games: NEW GAME, QUICK GAME, New Game... in the GAME MENU, and a network game the player hosts.
* A game keeps the version it began with. Its save holds it. Saves from before are the original's, and so is a game
  begun from one of the original's own saves.
* In a network game everyone plays the host's version, as it comes with the game's settings; a resumed game has its save's.
  The players are told in the lobby when it is 1.3.

## Steps

1. `moo3_sim::Edition` (`Original`, `V1_3`) in `GalaxyConfig` and `GameState`. A game of the original's hashes and is stored
   byte for byte as before, so older saves and their stored states go on loading; a 1.3 game counts its edition in the hash.
2. `moo3_net::Settings::edition`: save version 24, protocol 145. No past rule: no turn plays another way. `rules-145.moo3save`.
3. `Options::edition`, the box and its list on the main menu, the host's settings, the lobby's line. `--rules original|1.3` for the
   client and the headless program, for tests of the rows to come.
4. Tests: old saves, both editions through save and load, two players with a 1.3 host, the menu's clicks.
5. Older saves (`MOO3_RE/saves134/go.txt`), `driver.sh parity`, pictures of the menu with the list shut and open and of a new
   game under each.
6. `save-format.md` (how a 1.3 rule asks the switch), plan row, handoff.
