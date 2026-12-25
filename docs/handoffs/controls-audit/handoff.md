# Handoff: controls audit

Thread goal: find every control in the client that looks right but does not
work. Finding and reporting only.

## Result

[`docs/parity/controls-audit.md`](../../parity/controls-audit.md): twelve
faults, worst first, with the port's place in the code, the original's
handler and how sure each finding is; a table of smaller differences; how
the five open candidates were settled; a table of the screens compared
control by control.

The main finding: the port records an order and applies it at END TURN,
where the original also acts on the player's own copy at once. A screen
that does not fold the waiting orders into what it draws looks dead. That
is behind the new task force that cannot be moved the turn it is made, the
confirmed design that shows nowhere, MARK OBSOLETE and CLEAR QUEUED.

## For the fix threads

- Faults 2, 3, 4 and 5 are the Ship Design thread's.
- Faults 1 and 6 to 9 each went to a fix thread of their own on
  2026-12-25.
- Faults 10 (expedition), 11 (history graph) and 12 (`m` key) were found
  later the same day and have no thread yet.
- One general fix is worth weighing before five small ones: draw every
  screen from the game with the player's waiting orders applied
  (`main_screen::fleets_after` does this for task forces only).
- Fault 7 needs a new order (no `Command` sets a research lock).

## How to redo or extend it

- Controls come from `DataTags.mob` through `moo3_data::layout`; a control
  is a rect with one of the hook classes in `screen::CLICKABLE` plus
  `SRTXTEDT`, `UISLDRTM`, `DRAGDROP`, `EUINDROP`, `SMPLDRAG`, `RTMBHDLR`,
  `MOUSEHDL`.
- The original attaches callbacks by a hook's own name (rect `ToClassR`
  has hook `ToClassB`), a C string in `moo3.exe`. The setup function that
  mentions the string also names the callback. Rect names are not in the
  program.
- Ghidra with `tools/re/ghidra/Decomp.java` reads a handler in seconds
  once the program is imported and analysed (about 25 minutes in a cloud
  container). Its output stays out of the repo.
- The working lists (controls, hook to callback table) were scratch files
  and are gone with the thread's container; the steps above remake them.

## Not done

- Nothing was watched running beside the original; every verdict is from
  reading both programs.
- Battle screens (set aside).
