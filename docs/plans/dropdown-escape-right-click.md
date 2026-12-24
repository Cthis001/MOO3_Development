# Plan: Escape and the right button on open lists (row 7.14)

Follows [`dropdown-lists.md`](dropdown-lists.md) (PR 513).

## Causes found in the port

- Escape first asks `Hud::close_list` (`open_list.rs`), which knows only the
  shared list and PERSONNEL's. The planet window, the foreign matrix and the
  diplomacy exchange keep their own, so Escape goes on to `hud.open.take()`.
- The same three, PERSONNEL, the ground force and the task force screens never
  look at which button was pressed when it is on a box.

## Steps

| Step | What | Done when |
|---|---|---|
| A | Trace in the original: the right button on a box, on a line and off the list; Escape with a list open | `ui-layouts.md` says it, with addresses |
| B | The trace shows the original closes the screen, list and all, so the port matches it: Escape in the game never closes a list alone, on any screen; row 142 of `original-bugs.md` | a test: Escape closes the screen and its list |
| C | A right press opens no list on all six, does nothing on an open list or its box, and closes the list from anywhere else | a test for each |
| D | `cargo fmt`, clippy, client tests; PR; merge on green Windows and Linux | merged |
| E | `ui-layouts.md`, row 7.14, `handoff.md` | in the same PR |

Not here: the design wiped by a new size, class or mission (Ship Design thread).
