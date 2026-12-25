# Plan: the `m` key and Victory's graph and Deploy button

Faults 10, 11 and 12 of the controls audit (`docs/parity/controls-audit.md`,
PR 568), on one branch.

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

Changed on the way: `Session::view()` reached main first (PR 569) and carries
out `FormExpedition` already. So this is a check, on the same branch.

1. In the running client: the outbound line, its ship count, the size list and
   the button after one press, two presses, no ships left and END TURN.
2. Against `0x45e790` and `0x62d0a0`. Fix only what differs.

## Check

Each control in the running client with the original's files and the KLACKON
turn-200 save, before and after, in `MOO3_RE/victory-controls`. Then fmt,
clippy and the whole suite once.

Left out: dragging panels about.
