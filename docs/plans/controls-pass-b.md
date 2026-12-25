# Plan: gaps from QA copy B's controls pass (row 7.14)

**Goal:** the port faults QA found by using every control on the star map, SitRep,
Technology and Planets screens (build 081bbff, KLACKON turn 200) are fixed, or
shown not to be faults.

Rules for each item: see it on current main first, find the original's reason in
`moo3.exe` (or the running game), then a failing test, then the fix. Keep the
original's quirks and list them in `docs/original-bugs.md`. An item that does not
show again is written down as such, not changed.

## Items

| # | Port | Original |
|---|---|---|
| 1 | A right click on a queued item in ITEMIZED BUILD LIST opens the Biodiversity help box of the planet screen behind it | Nothing opens |
| 2 | Achird I, research funding 4%: 712 Research Points after MILITARY INFO is opened and closed. Once, with military funding raised, 2127 Production Points | 234; 1583 |
| 3 | The Trghugu ship at Pinell is teal with a teal arrow, and is a different ship picture | Purple (another shape), pink arrow |
| 4 | Left drag moves the star map | Only right drag does |
| 5 | Planets tab: after DETAILS changes the list stays where it was scrolled | It jumps to the highlighted planet |
| 6 | LOCATION map: cyan and pink squares under stars, three ticks on the top edge; the stars also sit about 50 px higher | Neither |
| 7 | Technology MATRIX, SELECTED ITEM INFORMATION heading: "Mathematics & Computers", "Economics & Business", "Biological Sciences", "Social Arts & Science" (the tabs are right) | "Mathematics", "Economics", "Biology Sciences", "Social Sciences" |
| 8 | MATRIX cells: not yet available mid grey with white words; the one being researched black | Light grey with grey words; mid grey with black words |
| 9 | "Next Level" 60% and 27% (Physical, Social) | 59% and 26% |
| 10 | MATRIX scroll arrow moves a little further | |
| 11 | RESEARCH: the information box keeps its scroll place when another school is picked; the tab takes no click just above it | Starts at the top; takes it |
| 12 | Planet screen: a food shortfall (3 of 23) is white | Yellow |
| 13 | After paging with the arrows, BACK highlights the planet first opened | The one last shown |
| 14 | SCRAP ITEM leaves opened groups of the build list open | Closes them |
| 15 | With a side panel open BACK and the arrows are covered | They show, but under ECONOMICS (corrected 2026-12-25) |
| 16 | The enemy fleet list leaves out a half visible fifth row | Drawn cut |
| 17 | A game loaded in the same session goes back to the start view, and keeps the last tabs of Finance, Empire and Victory and the Planets filters | The map stays where it was; the first tabs show |
| 18 | Personnel, after going Espionage, Leaders, Espionage: RECRUIT THIS SPY TYPE stays lit | Greyed (on first opening it is lit in both) |
| 19 | Ctrl+A in a name field (Save Game's) types "a" | Nothing |
| 20 | A right click works as a left click on most controls, and gives orders on some | It only shows help, but where the original gives it a use |

13 to 17 were seen once each: confirm them before anything else is done.
Tax Income changing before END TURN was also on the list and is done (PR 578).

## Steps

1. Check 2 on current main (PR 565 and 578 touched these figures).
2. 3: is it one species' ship picture and colour, or every empire's? Compare the
   save's empire numbers, colours and species with what the port reads.
3. Trace and fix 1, 4, 5, then 6 to 12, then what is confirmed of 13 to 17.
   Item 4 may meet the panel dragging work on another branch; keep it small.
4. Try each fix in the running client, on the KLACKON turn 200 save.
5. fmt, clippy, tests; `ui-layouts.md`, `original-bugs.md`, row 7.14, handoff; pull request.

## Outcome (2026-12-25)

All are fixed but the second half of 17, which was left alone. Details of the
original are in `docs/reverse-engineering/ui-layouts.md`. "Window" means
seen in the running client, driven with posted mouse messages, on the KLACKON
turn 200 save. The original was read, not run.

| # | Cause, with the original's address | Checked |
|---|---|---|
| 1, 20 | Buttons, sliders and lists read the left button only (`0x7336d0`); help went to what lies under a panel | tests, window |
| 2 | Another panel closes ECONOMICS over a still picture of the screen (`0x571f00`), so `0x5782c0` writes nowhere: the old figures stay | test, window (46 stays, 120 after ECONOMICS is closed by itself) |
| 3 | Pictures go by the empire's species (`0x588e50`, `0x565150`), not the race screen's order; the arrow takes the owner's colour (`0x747280`) | tests, window |
| 4 | The map reads the right button's drag (`0x567c00`) | test, window |
| 5 | DETAILS brings the picked line into sight as the other boxes do (`0x4c8480`) | test, window |
| 6 | 0.65 pixels a parsec from `plsLocRR` (`0x4cc5e9`), no owners' marks | test, window |
| 7, 9 | The tabs' names; the share is cut, not rounded (`0x45abaf`) | test, window |
| 8 | The box's grey and white tiles (`0x459f40`) | test, window |
| 10 | The list scrolls by pixels (`SCRRHOOK`), five of the thumb's | test, window |
| 11 | A school's pick presses its first possibility; the frame sits at (0, 21), `MnusDstR` | test, window (click at 405, 63) |
| 12 | `0x572b30` | window; its colour has no test of its own |
| 13 | `0x4c7c30` | test, window |
| 14 | The list is made anew when an entry goes (`0x57545a`) | test, window |
| 15 | Corrected 2026-12-25 (QA section 181): the strip is not a layer over the panels. A panel lies over BACK and the arrows where it reaches them, which only ECONOMICS does; under any open panel they are a still picture and take no click (`0x571f00`; `ui-layouts.md`, "Planet information") | test, window |
| 16 | The list scrolls by pixels (`SCRRHOOK`) | test, window |
| 17, map | The view is kept as play ends (`0x4514c0`) and put back (`0x450220`) unless a new game cleared `0x9eba0f` (`0x4542f0`) | test of the rule, window |
| 17, tabs | Nothing to change: neither game sets them back on a load, see below | QA in the running original |
| 18 | `0x445140` runs before the button is there as the screen opens; the tab (`0x4484b0`) runs it again | test, window |
| 19 | Characters come from `WM_CHAR` only (`0x6e5340`) | test only: posted messages cannot hold Ctrl down |

17's tabs, settled 2026-12-25: QA loaded a game in the original without quitting, and
nothing was reset. Finance stayed on LEDGER, Empire on DEVELOPMENT PLANS, Victory on
HISTORY, and a ticked Planets filter stayed ticked. Only a freshly started original
opens on the first tabs with the filters clear. The port was right as it is.

Seen on the way and not changed:

* ENVIRONMENT's "View Specific to" lists all 20 species in the original
  (`0x57e790`), 8 in the port.
* In the original a fleet dragged with the left button onto a star is sent there
  (`0x49de40`).
* In some of cthis's screenshots the planets' headings may sit 2 to 3 pixels
  further left than the port's (an automatic comparison only).
