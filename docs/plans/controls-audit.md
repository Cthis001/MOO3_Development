# Plan: find the controls that look right but do not work

Asked for by cthis on 2026-12-25 after the Shipyards screen turned out to draw
as the original while its buttons did nothing useful. This thread finds and
lists; other threads fix.

## Steps

1. **List the original's controls.** `DataTags.mob` holds every screen as the
   original's own UI editor saved it. Every rect with a button, tick box, radio
   button, slider, drop-down, text box, list or drag hook is a control. Dump them
   per screen with their label and help text (workspace only, never the repo).
2. **Find the port's side of each.** The client handles a control by its rect
   name. A control of a layout the client shows whose name the client's code
   never mentions is a first candidate for "does nothing".
3. **Trace each handled control.** Read the screen's click, key, wheel and drag
   handlers from `main.rs` down to the `Command` or the client state it changes.
   Sort each control: does nothing; waits for END TURN with no sign on screen;
   differs from the original; works.
4. **Check the original.** Find the original's handler by the rect name's tag in
   `moo3.exe` and read what it does, for each control that is not plainly
   working.
5. **Keys.** Compare the original's hot key list with the keys the client takes.
6. **Write the list**, worst first, in `docs/parity/controls-audit.md`: where the
   fault is in the port, what the original does, and how sure the finding is.
7. **Handoff.**

## Not in scope

* Fixes.
* Quirks kept on purpose (`docs/original-bugs.md`).
* The Ship Design screen's own faults go to its fix thread; noted only.
* Battle screens (row 8.1), set aside until cthis's playthrough.
