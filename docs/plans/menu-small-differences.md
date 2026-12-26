# Plan of execution: the menu screens' small differences (2026-12-25)

Goal: settle the six small differences QA found between the port's menu
screens (build 2182f81) and the original's. Layout, wording, buttons and
questions already match. The original's own faults are kept.

1. **Look before changing.** Compare QA's pictures and the captures of the
   original with the port at 800 x 600, pixel by pixel, and read the exe for
   each rule. Change only what is a real difference.
2. **Name boxes' cursor**: a thin line, blinking, only in a box with the
   focus; CHOOSE RACE, RACE PICKS and SAVE GAME give their box the focus on a
   click, and the cursor goes to the letter clicked.
3. **Multi-player Setup**: SEND MESSAGE grey as the original has it; the last
   address used in the boxes.
4. **GAME OPTIONS** bar colours, **LOAD GAME** frame, **Master's Notes** on a
   fresh install: check.
5. **Text weight**: find the cause. If it is in every screen's text, write it
   down for a thread of its own.
6. **Check**: tests for each rule, fmt, clippy, all tests, pictures before and
   after; `ui-layouts.md`, the plan's row, `handoff.md`; one PR, merged once
   Windows and Linux pass.

## Result (2026-12-25)

* Step 2 done, and more widely than planned: the cursor is the same in every text
  box, and START NEW GAME's auto-run box follows the same rule of the focus. Its
  first digit now goes after the 0 it opens with, as the original's does. Checked
  in a live window: nothing typed before the click or after a click elsewhere, and
  the line changes every half second. The rules are in `ui-layouts.md`, "Text
  boxes: focus and cursor".
* Step 3 done. The address was right already: the port keeps `lastIPAddress` and
  fills the boxes from it, and QA's copy had none kept. The empty chat pane's
  scroll bar, which the original does not show, is gone too.
* Step 4: no fault in any of the three. Lit bars are (107,251,0) in the original
  and (103,253,0) in the port, unlit (173,219,140) and (166,212,135). The frame's
  white starts at 78 and its dark border at 68 in both (measured against the
  original's SAVE GAME; there was no picture of its LOAD GAME). Master's Notes are
  on with no settings file.
* Step 5: in every screen's text, so nothing changed; the finding is in the
  handoff.
