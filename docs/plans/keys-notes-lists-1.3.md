# Plan: keys, notes, lists and the clock in 1.3 (row 10.45)

cthis chose it for 1.3 on 2026-12-31: [original-bugs.md](../original-bugs.md) rows 79, 87, 120, 121, 135, 143, 158, 176, 183, 197 and 206, and
its entries on the `m` key, Escape, `c`, `h`, `s`, `f`, Enter, Ctrl+S and the HISTORY graph. A game of the original's keeps them all.

## What changes in a game of 1.3

| Bug | In 1.3 |
|---|---|
| 79 | An alarm set for 12 AM rings at midnight and one for 12 PM at noon |
| 87 | NEXT on the first note of SHIP DESIGN goes on to the second |
| 120 | Without a vote in the Senate, SECOND THIS BILL, CAST VOTE, the vote's choices and PROPOSE THIS BILL are grey and do nothing |
| 121 | ALLIES and ENEMIES name every empire of a power, not one of those tied |
| 135 | The hot key list names what F6 to F9 open, and `<` and `>` do what the list says everywhere: the first and the last planet |
| 143 | Escape over an open drop-down list closes the list only |
| 158, 176 | RECRUIT is grey whenever the spy line is full, and DELETE SELECTED when it is empty, also right after a spy is recruited or deleted |
| 183 | Another list in the encyclopedia starts at a place it has: the bar and the lines agree, and no list shows empty |
| 197 | A spy's line in SITREP picks that spy in LIST OF SPIES, on whatever line they stand, and the list scrolls to them |
| 206 | DONE on ORBITAL ATTACK or a ground battle leaves the picks made for the other battles |
| `m` | It shows the screen's first note that is due and not seen yet, or the first again, and marks only that one as seen |
| Escape | It closes one thing: the topmost. A question over SAVE GAME, a panel over a note, Race Picks opened from GAME MENU and HISTORY on the end screen each close alone |
| `c` | It does nothing behind a panel, and works again once the panel is gone |
| `h`, `s`, `f`, Enter | They do nothing behind a panel. Enter still confirms the question about ending the game |
| Ctrl+S, Ctrl+O | They do nothing while that panel is already open |
| HISTORY | The sideways bar's arrows step evenly. The newest turn shows and can be clicked. On the end screen the graph opens on this game's last turn with the player's own empire, and its bars scroll it |

## Our texts

cthis can change any of these here; the test `our_texts_are_the_plans` holds the code to this table.

| Where | Text | Why |
|---|---|---|
| Hot key list, F6 | View Foreign Office | The original's list has no words for this screen |

The lines for F7, F8 and F9 use the original's own words for planets, shipyards and victory.

## Choices made

* **The flags' bar on CHOOSE RACE** has the same sideways bar and the same fault. No game is at hand there, so it goes by the version picked
  on the main menu, as the setup screens of row 10.44 do.
* **The hot key list** is drawn by the version of the game in play. Nine lines now stand where eight did: F1 to F9 move a little closer
  together and nothing below them moves.
* **Escape still asks to end the game** with the star box, a fleet's panel or GAME MENU open, and does nothing under a Master's Note that lies
  on top. Neither is among the bugs chosen.
* **The alarm's own words** say 12:05 AM where the original says 0:05 AM.

## Only the client: no protocol number

Nothing here is a turn rule, a save or a message. `MastersNotes` lives in `moo3-sim` but is neither part of the turn nor of its hash. Orders a
watcher could send from the Senate were without effect, and the screen no longer sends them.

## Steps

1. `Hud::newer`, set from `GameState::edition` before keys, clicks and notes are used, for what has no game at hand.
2. `main.rs`: Escape, the keys behind a panel, Ctrl+S, `<` and `>`.
3. `masters_notes.rs`, `options.rs`, `senate_screen.rs`, `main_screen.rs`, `scroll_bar.rs`, `personnel.rs`, `encyclopedia.rs`, `orbital.rs`,
   `invasion.rs`, `hotkeys.rs`: the rows above.
4. Tests in both versions that run without the original's files.
5. Format, Clippy, all tests. Plan row, bug rows, ui-layouts.md, handoff.
