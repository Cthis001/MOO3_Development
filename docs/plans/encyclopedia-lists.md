# The encyclopedia's links and list go as the original's (row 9.30)

QA, KLACKON turn 200, build 2182f81: three differences, all else alike.

## What the original does (read from the program)

* **See Also** (`0x4b7240`). After every link but the last it adds `/p`
  (`0x9025b1`), a line break: one link a line, no comma. No topic has more
  than four, and four fit the box.
* **The end of the list.** The `SCRRHOOK` is on `ListRect` itself, 395 high,
  not on the 393 inside its frame, and the way to go is the rows' height less
  the hook's own rect (`0x7046c0`). So at the end the list stands 4 pixels
  into its top row, not 6. A row's words are in a rect 20 high, in the middle
  (flag `0x40`), 12 counted for the line: they start 4 down, and none is cut.
* **Table of contents to index and back** (`0x4b7af0`). It empties the list
  (`0x4b7ee0`), fills it (`0x4b7c90`) and sets its new height, and moves
  neither the list nor the thumb. `0x7046c0` takes the new height and leaves
  the list where it stands; only a thumb past its new way is pulled back
  (`0x706c10`), which does not move the list. So the index, which is shorter,
  shows nothing when the contents stood past its end. FIND IT does go to the
  top (`0x4b7890`: `SS000001`, slot 17 with 0).
* **Getting back.** An arrow, the wheel or a held thumb puts the list where the
  thumb says (`0x706950`, `0x7061a0`), so any one brings the rows back. The
  track goes a box's height from where the list stands (`0x704070`), no
  further than its ends, and the thumb follows (`0x7067d0`).

## Steps

1. `encyclopedia.rs`: links joined by `/p`; the list's `Fit` 395 high; a row's
   words where the original's are.
2. `Window` keeps where the list stands apart from its bar when the rows
   change, until the bar moves again.
3. Tests for each; before and after pictures with the install.
4. `ui-layouts.md`, `original-bugs.md`, row 9.30, `handoff.md`; PR; merge
   once Windows and Linux pass.
