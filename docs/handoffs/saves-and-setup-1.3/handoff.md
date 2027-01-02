# Handoff: saves and the multiplayer setup in 1.3 (row 10.44), 2027-01-02

## What this thread did

[Plan](../../plans/saves-and-setup-1.3.md), with which version decides what. The client only: no protocol number, no `PastRules` entry, no new kept
save. The original's games, and the setup screen with Original picked, are as they were.

| Bug | In 1.3 | Goes by the version of |
|---|---|---|
| 14 | a loaded single-player save keeps its turn timer | the save |
| 200 | SAVE GAME, a star's and a planet's RENAME open with the whole name marked | the game |
| 215 | Escape closes LOAD GAME over MULTI-PLAYER SETUP | the main menu's pick |
| 216 | RESUME GAME leaves the player's name alone | the save |
| 230 | players of a resumed game get the empire of their name; a stranger is lent a free one until its player comes | the save |
| REFRESH SERVERS | searches at once, with IP Address chosen too, and says what it found | the main menu's pick |
| An address | typed in one go, points and all, or pasted with Ctrl+V | the main menu's pick |

* **For both versions**: a game that is opened starts its turn's clock anew. One opened at a turn of the same number used to take over the
  clock of the game before.
* **New library**: `arboard` (without pictures) reads the clipboard.

## Checked

Unit tests in both versions, with real lobbies over sockets for the resumed game. Reading the clipboard was tried on Linux (X11), not on
Windows. The screens themselves were not seen: they need the original's files.

## QA on one PC, two windows

Each window needs settings of its own, or both have one name: start the second with `MOO3_SETTINGS` set to another file, and `MOO3_SAVE_DIR`
to another folder. Pick 1.3 at the version number on the main menu of both, unless a step says Original.

1. **Turn timer.** NEW GAME with a turn limit of 10 minutes. End a turn, SAVE GAME, go on for a minute, LOAD GAME: the time display still
   counts down, from 10:00. Close the program, load again: the same. Original: no time left is shown after loading.
2. **Marked name.** Ctrl+S: the name in the box is marked; type `zz`: the name is `zz`. Again with End first: `zz` comes after the name. Again
   with a click in the box: the mark goes. A star's RENAME (system screen) and a planet's: the same. Original: typing adds to the name.
3. **Typing an address.** MULTI-PLAYER, IP Address: the first box is marked. Type `127.0.0.1`: the four boxes hold it, whatever they held.
   Click the third box, type `5`: that box alone changes. Tab marks the next. Backspace in an emptied box goes back one.
4. **Pasting.** Copy `My address: 127.0.0.1:25711` in Notepad; Ctrl+V: the boxes hold 127.0.0.1. Copy a word without an address: a line says
   so and the boxes stay. Copy `127.0.0.1:25790`: a line says that the port is left out.
5. **REFRESH SERVERS.** Window A hosts a game with LAN chosen. In window B choose IP Address and press REFRESH SERVERS: "Looking for games
   ...", then within a second how many were found, and A's game is in the list. Between two windows on one PC the search may find nothing: then
   do it between two PCs. Original: nothing happens.
6. **Escape.** RESUME GAME, Escape: LOAD GAME closes, MULTI-PLAYER SETUP stays. With the question about deleting up, Escape closes the
   question alone. Escape again on the setup screen goes to the main menu. Original: Escape does nothing over LOAD GAME.
7. **The player's name.** Window A is "Ann", B "Bo". Ann hosts, Bo joins; on the race screen both keep their names; play two turns, save in both
   windows, leave. In B: RESUME GAME, LOAD its own save. Player Name still says Bo. CANCEL, CREATE GAME: still Bo.
8. **Own empires.** Go on from 7: Bo presses CREATE, Ann joins, LAUNCH. Each has the empire they had, with its orders, and no desync in two turns.
9. **Original as before.** The same as 7 with Original: LOAD puts the first empire's name in Player Name.
10. **Mixed.** With Original picked on the main menu, resume the 1.3 save: names and empires as in 1.3, and the chat says the game is 1.3.

## QA on two PCs, and a third window

The same build on both. Three players, "Ann" and "Bo" on one PC (two windows), "Cy" on the other; a 1.3 game of two turns, saved by all.

1. Ann hosts her save. Cy joins first, then Bo: the host's list shows each with their own empire. LAUNCH, two turns, no desync.
2. Ann hosts again. Somebody called "Zed" joins: every player reads that no empire is called Zed and which one Zed gets. Then Bo joins: if Zed had
   Bo's empire, Bo gets it and a line says what Zed has instead.
3. In the list the host gives Zed another empire by hand: it stays Zed's when the next player joins.
4. REFRESH SERVERS from the other PC, as step 5 above. With the firewall shut for UDP 25711 it says that no game was found.
5. Copy the address on one PC from a chat or mail, paste it on the other, REQUEST JOIN.
6. An Original game with the same three: Cy, joining first, gets the first free empire, as before.

## Left, as leads

* **A save holds empires' names, not players'.** Who typed another name on the race screen is not known by their own: they get a free empire and
  everyone is told. Keeping the players' names needs a new save format and a protocol number.
* A player can type that empire's name as Your Name to get it, as when they come back to a running game.
* The save list: whether the original orders names with their ".gam" ("A B" before "A") was not looked up. It concerns the original's version.
* `--multiplayer` opens the setup screen by the version remembered, not by `--rules`.
* What the threads before this one list under "Left" stands.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* A 1.3 game saved after it was loaded by an older build has lost its timer already: not a bug.
* `TextField::whole` marks at once, but the press that opened the box puts a cursor in it a picture later: set `Hud::box_whole` too.
