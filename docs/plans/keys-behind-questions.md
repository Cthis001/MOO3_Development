# Plan: keys behind questions, notes and panels, as the original has them

QA (KLACKON, turn 200) found three keys that still differ after the hot key work
([hot-keys.md](hot-keys.md)): Escape on the main menu closes the port; Ctrl+S and
Ctrl+O do nothing behind "Do you want to end the current game?"; `b` does nothing
behind a Master's note.

1. Read each game state's own key handler, the note's gate and Escape's, for every key
   behind every kind of panel. One table of it in
   [ui-layouts.md](../reverse-engineering/ui-layouts.md#keys-behind-panels-notes-and-questions-922).
2. Read what becomes of a panel when another opens over it.
3. Failing tests, then the fix. Client only: no turn rule, state hash or `PROTOCOL`.
4. Try every changed key in the running client, held for half a second.
5. fmt, clippy, the tests with and without the install; notes, plan row, handoff.

## The fix

* The port kept one flag for each panel, so nothing could lie over anything. The panel on
  top keeps its field; what it covers waits in `Hud::under`, lowest first. `Hud::cover`
  puts the top one there before another opens, `Hud::settle` brings it back.
* A note remembers how many panels it lies on (`Hud::note_at`), so a panel can cover it.
* `Hud::press_key` takes Ctrl+S and Ctrl+O first, then asks whether a text box has the
  keys, then the note, then the panel on top, then the screens as before.
* Keys that move the covered map wait in `Hud::unseen` and act when it shows again.
* `Hud::close_panel` is Escape's order (`0x452160`), with its dead cases.
* No key ends the program: only Quit Game's CONFIRM, the main menu's QUIT and the window's
  own button do.

## Left out

* The questions of SHIP DESIGN and of the task force screen: only Ctrl+S and Ctrl+O are
  let through there; which other keys act was not read.
* Enter on the question about saving over a save: the port confirms, not traced.
