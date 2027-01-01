# Plan: small screen differences QA found on 2027-01-01 (row 7.14, leftover)

Each was looked up in the original first. Only what differs is changed.

## What the original does, and what to do

| # | QA's finding | The original | Here |
|---|---|---|---|
| 1 | Research shares moved on the Technology screen are not in a save made while it is open | Orders go out as the screen closes (`0x45bae0`), and SAVE GAME keeps no order of the turn at all (original-bugs 217) | **Change**: the save holds the orders the open screen would give if it closed now. The screen and the game stay as they are |
| 1b | A share of 9 or 17 read 10 or 16 after a load | Closing shifts the shares again (original-bugs 144) | Leave: the same without a save. Version 1.3 keeps the shares as shown |
| 2 | "Owned Planets" is ticked at a fresh start | None is: read from memory and seen, with three saves | Leave |
| 3 | The star panel's words stand too low | The words stand where the layout puts them. The middle of the panel's own rect goes on the star (`0x56edc0`), not the ring's | **Change**: no nudges by hand, and the panel 2 up |
| 4 | "Project status:" is missing on a loaded save | The events are in the save (`NOSYNCSV`); those of last turn are shown, newest first (`0x4588f0`) | **Change**: read them as an original save opens |
| 5 | Escape with HISTORY open on the end screen goes to the main menu | The same (`0x4b98f0`) | Leave |
| 6 | The winning turn's autosave goes on without a winner | The same: the turn's last step saves (`0x4d2628`) whatever happened, and no save holds the end (`0x9eb991`, cleared by every load) | Leave |
| 7a | A species tab shows other races and leaves the picked one | The same: the tab's handler (`0x4246d0`) fills the three cards and no more | Leave |
| 7b | Escape over a star's panel asks to end the game | The same, seen | Leave |
| 7c | Closing the window quits without asking | The same: `WM_CLOSE` goes to `DestroyWindow` (`0x6e5520`) | Leave |
| 7d | The battle's "Task Forces in Battle" box starts empty | The same: it lists the picked forces | Leave |
| 7e | An outpost reads "0 / 59" in the Planets list and 141 people in the system view | The same: the list counts in whole units of people, SURVEY in thousandths (`0x48ea50`), so 0.141 is 0 and 141. An outpost does not own its planet | Leave |

## Steps

| Step | What | Done when |
|---|---|---|
| A | `Hud::orders_on_closing`, used by both ways SAVE GAME is carried out | a test without the game's files saves with the screen open, loads, and finds the shares |
| B | `main_screen`: `TITLE_UP` and `FOOT_DOWN` go, the panel's middle is its rect's | a test on the places; pictures beside the original's |
| C | `main_screen::SavedEvents` from `NoSync::notes` | a test with made-up events; picture beside the original's |
| D | `ui-layouts.md`, `original-bugs.md`, row 7.14, handoff | pushed |

No turn rule and no protocol number changes.
