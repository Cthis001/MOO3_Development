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

- All twelve faults were fixed the same day: #569 (1, 10), #570 (6 to 9),
  #572 (2 to 5), #574 (11, 12). The list carries a status table.
- Still open: the smaller differences in the list's table, panel dragging
  first among them.
- The general fix exists now: `Session::view()` (#569, #572).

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
