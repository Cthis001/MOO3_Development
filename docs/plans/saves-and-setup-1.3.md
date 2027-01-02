# Plan: saves and the multiplayer setup in 1.3 (row 10.44)

cthis chose it for 1.3 on 2026-12-31: [original-bugs.md](../original-bugs.md) rows 14, 200, 215, 216 and 230, "REFRESH SERVERS" and
"An address cannot be typed". A game of the original's, and the screens with Original picked, keep all seven.

## Which version decides

Some of this happens before there is a game. What concerns a game goes by that game's version; what is only the screen goes by the version
picked on the main menu.

| Row | What 1.3 does | Goes by |
|---|---|---|
| 14 | A single-player save that is loaded keeps its turn timer; each loaded turn starts with all its minutes | the save |
| 200 | SAVE GAME opens with the whole name marked, so typing replaces it. So do the RENAME boxes of a star and of a planet (one routine, `0x490c20`) | the game being played |
| 215 | Escape closes LOAD GAME over MULTI-PLAYER SETUP; with the question about deleting up, the question alone, as over the main menu | the main menu |
| 216 | RESUME GAME leaves the player's name alone | the save picked |
| 230 | Who joins a resumed game gets the empire of their name | the save hosted |
| REFRESH SERVERS | searches at once and says what it found, with IP Address chosen too. Grey once joining | the main menu |
| An address | typed or pasted in one go | the main menu |

So a 1.3 save hosted from a main menu set to Original still seats its players by name, and an Original save renames its host even from a menu
set to 1.3: that game is the original's.

## Details and choices

* **Typing the address.** A point (or a comma, as some number pads type) goes to the next box, and so does a fourth digit, which lands there. A
  box that is entered by a click, Tab or typing on is marked whole, so what is typed takes its place; a second click puts the cursor. Backspace
  in an empty box goes back one. Picking IP Address puts the cursor in the first box.
* **Pasting** (Ctrl+V, Shift+Insert) works in the address boxes, and with IP Address chosen and no box in use. The first address in the copied
  words is taken. A port other than 25711 is left out and the player told, since this screen joins at 25711 only. Names and chat take no paste: not asked.
  Reading the clipboard needs a library: `arboard`, without its pictures.
* **Empires by name.** A save holds the empires' names, not the players'. An empire has its player's name unless they typed another on the race
  screen. So: the host keeps the empire of whoever saved it, unless only another empire has the host's name. A guest gets the empire of the
  name they go by, else of the name they typed, capitals or not, even if someone without an empire of their own name had it meanwhile, who then
  gets a free one. Who has no empire of their name gets the first free one, and everyone is told. What the host picks in the lists stays.
* Holding the players' own names in the save would settle the rest, but needs a new save format. Left as a lead.

## Only the client: no protocol number

No rule, order, message, save format or hash changes. The turn timer was in the save all along.

## Steps

1. `setup.rs`: the version, typing, pasting, REFRESH SERVERS; `search.rs`: search again at once.
2. `saves.rs`: the marked name, the save's version with its names; `main.rs`: timer, Escape, clicks, paste, both RENAME boxes.
3. `net.rs`: seats by name.
4. Tests in both versions beside each. Two windows on a virtual screen, as far as that goes without the original's files.
5. Format, Clippy, tests. Plan row, bug rows, ui-layouts.md, handoff.

The save list's order of names with ".gam" is a question of the original's own order, not one of these bugs: left as it is.
