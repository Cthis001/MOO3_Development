# Plan: the `m` key and Victory's graph and Deploy button

Faults 10, 11 and 12 of the controls audit (`docs/parity/controls-audit.md`,
PR 568). B and C go first on a branch of their own from main; A goes on a
second branch, on top of them and of `Session::view()`.

## B. The `m` key (fault 12)

1. Read `0x4ee2b0`, `0x4ed8a0`, `0x4ee2f0`, `0x4ee790`, `0x4ee890` and the
   key table `0x41b270`.
2. `MastersNotes::again` in `moo3-sim`: every note of the screen that last
   asked, as the original shows them. The box's check changes its button
   (`0x4ee790`), which the port left out.
3. `HotKey::Note`, small `m` only. With a note up it presses the button; the
   text boxes, the saves and the front screens keep it from the notes, as
   they do every other hot key.
4. Tests for each, then `masters-notes.md`.

## C. The HISTORY graph (fault 11)

1. Read `0x460a70`, `0x45f4c0`, `0x460e90`, the bar's `0x705b60`,
   `0x706950`, `0x706b60`, `0x706c10`, `0x7061a0` and its region's `0x7046c0`.
2. A press on the graph picks the turn under it; a drag does nothing more.
3. Two bars from `scroll_bar.rs`: `Bar` down the side, and a small `Across`
   on top of it for the one along the foot, whose arrows go by another sum.
   The thumb drag learns to go sideways.
4. Where they stand: at their far ends when the tab opens; the upright one
   again when the scale or what is graphed changes.
5. The end game screen's HISTORY box uses the same code.
6. Tests for each, then `ui-layouts.md`.

## A. Deploy Expedition (fault 10)

1. Merge the branch that has `Session::view()`.
2. `FormExpedition` in it, by the code the turn runs, with the numbers the
   turn gives. Victory draws and clicks on the view; a second press must not
   count ships twice.
3. `Session::state` stays as it is until END TURN: hashes, saves and network
   play the same with and without a look at the view.

## Check

Each control in the running client with the original's files and the KLACKON
turn-200 save, before and after, in `MOO3_RE/victory-controls`. Then fmt,
clippy and the whole suite once.

Left out: dragging panels about.
