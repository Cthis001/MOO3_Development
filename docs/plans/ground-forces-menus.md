# Plan: the game's buttons over GROUND FORCES and SHIP TASK FORCE (row 7.14)

QA on build 2a92012: with GROUND FORCES (ASSEMBLY) up, GAME MENU, SITREP,
TURN and the bottom tabs light up under the pointer but do nothing. Only
CANCEL or Escape leads out.

## Cause in the port

`Hud::click` gives every click to the open `formation` or `task_force` window
before it looks at GAME MENU's list, the top bar and the tabs. `keys_wait`
turns the hot keys off for both.

## What the original does

Read in the program (addresses in `ui-layouts.md`, "The game's buttons over
the ASSEMBLY screens"). QA saw GAME MENU, SITREP and EMPIRE in the running
game; nothing else here was seen running.

| Pressed | Effect | The ASSEMBLY screen |
|---|---|---|
| Any of the eight tabs, SITREP, ENCYCLOPEDIA | its CANCEL is pressed, then the other screen opens | gone, with its picks |
| TURN | the turn ends, with no order from it | gone |
| GAME MENU and its six items | the list or panel comes over it | stays, with its picks |
| The time box | shows the next way of telling the time | stays |
| The money box, the figures | not buttons | stays |
| F keys, Space, Shift+Enter | as the buttons they stand for | as for the button |
| `?` | the hot key list | stays |
| `G` | every screen closes | gone |
| Keys that move the map | nothing | stays |
| Escape | a question or panel on top closes first, then this screen | gone |

Both screens hang on the same pointer, so one change covers both.

## Steps

| Step | What | Done when |
|---|---|---|
| A | Tests that fail: each button, GAME MENU's items, Escape's order, keys, clicks elsewhere, an open list, the typed name | they fail for the reason above |
| B | `Hud::click`: the list of GAME MENU first, then the two windows, which let clicks on the bars through to one shared `bar_click`; keys the same way; `Hud::escape`'s order; TURN closes the window at once | tests pass |
| C | Pictures of the running port from a copied save, before and after, one for each button | looked at |
| D | fmt, clippy, tests; `ui-layouts.md`, row 7.14, `handoff.md`; PR | PR open |

## Outcome (2026-12-24)

Done as planned, for both screens. The three tests failed before the change
and pass after it; they use made-up layouts, so CI runs them without the
install.

Pictures from a copied turn 80 save, build 2a92012 against this one, GROUND
FORCES opened from Urna II's MILITARY INFO:

* Before, no button did anything. After, all eight tabs, SITREP, TURN,
  ENCYCLOPEDIA, the time box, GAME MENU and its six items do as the table
  says. SHIP TASK FORCE was checked with GAME MENU, SITREP, TURN and EMPIRE.
* TURN with the screen up, picks changed or not, gives the same next SitRep
  as TURN without it, and no order. A force accepted before TURN is ordered
  once.
* With one of its lists down, a click on a tab only closes the list. A name
  being typed does not stop the buttons. ACCEPT for a transport still leads
  to SHIP TASK FORCE. These three were checked by pictures, not by tests.

The original was not run for this: what the table says beyond QA's three
buttons is read from its program.

Left: the planet screen is not there again when the SitRep or a tab's screen,
opened over it, closes. The port holds one open screen; that is older than
this change and wider than these two screens.
