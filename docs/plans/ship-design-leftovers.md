# SHIP DESIGN's leftover controls (row 8.7)

Goal: the Stealth filter, the Stealth box, held buttons and the wheel over an
open item panel work as in the original. DISCARD CHANGES? is checked only.
"Watched" was seen in a copy of the original (KLACKON turn 200 and a new
game); "read" is from its code alone.

## What the original does

1. **Stealth filter** (CURRENT DESIGNS, third box). ALL, ON, OFF: the callback
   `0x517970` keeps the line less one, and `0x5092b0` takes a design when its
   parts' `DefTgtRg` total (`0x49ec80`, 1 without one) is above 1 for ON and
   not above 1 for OFF. That is `Design::stealthy()`, the test of SHIP TASK
   FORCE's box. An ECM part is enough. Watched: ON shows NONE, then the one
   design with ECM II; the details beside the list stay.
2. **Stealth box** (NEW DESIGN, `SDButn10`). It is live. The click
   (`0x517890`, `0x504460`) sets the designer's `+0x4c0`, which only AUTO-BUILD
   (`0x504480`) reads: after the shields and before the weapons it adds the
   part with the most `DefTgtRg` that fits the free space (`0x50b900`). With
   none it stops there and the half-made design shows (`0x5179a0` does not look
   at the answer). Watched: ECM II (turn 200) and ECM I (new game) go in; the
   half-made design was only read.
   The tick lasts through AUTO-BUILD and other sizes, classes and missions.
   Opening the tab and CONFIRM DESIGN clear it (`0x508d60`). A click after
   CONFIRM starts from the last design. Quirk, watched: CONFIRM leaves the box
   drawn as it was, and so does a size, class or mission picked next, so a box
   that shows ticked can be off until the design is next drawn whole.
3. **Held buttons.** NEW DESIGN's + and - (`CALBKI32`, held `0x7345a0` does
   nothing) do not repeat. The arrows of WEAPONS' counts (`VLSPNBTN`,
   `0x6fff80`) do: after 1.0 s, a step each 0.04 s (`0x90b4ec`), from 1 to 999.
   Off the arrow they stop, and the second starts again when the pointer comes
   back. Letting go on the arrow makes one more step (`0x6fff20`). Watched: 0.6
   s 1 step, 1.5 s 13, 2.0 s 25.
4. **The wheel** (`0x706c10`, `0x7075a0`). Each bar looks only at whether the
   pointer is in its box, not at what covers it; the first one asked takes it.
   Watched order: SELECTED ITEM INFORMATION, the SPECIALS list and description,
   the parts list. So over a panel: the SPECIALS list scrolls; the description
   scrolls only left of SELECTED ITEM INFORMATION's box, which takes the rest
   even with nothing to scroll; elsewhere the covered lists scroll.
5. **DISCARD CHANGES?** is in main (PR 572).
6. **The item buttons after CONFIRM DESIGN** (added by QA). `0x516b40` greys the
   buttons and their words, and lights them only with a design to work on
   (`0x958e80`). The port greyed the buttons already, not the words.

## Steps (tests first in each)

1. `current_designs` filters by `stealthy()`.
2. `NewDesign` keeps the setting and the drawn tick apart. `designer` gets the
   stealth step for a person's AUTO-BUILD; the AI's call stays as it is.
3. The panel remembers the arrow held; the App repeats it as it does the
   research arrows. The port acts at the press, not at the release, so the
   total is the same for a button let go on the arrow. + and - stay as they are.
4. `design_wheel` asks the boxes in the original's order.
5. Try all of it, and DISCARD CHANGES?, in the running client with posted mouse
   input: KLACKON turn 200 and a new game, before and after.
6. ui-layouts.md, original-bugs.md, row 8.7, handoff.md; checks; push.

No order changes form, so PROTOCOL and saves stay.
