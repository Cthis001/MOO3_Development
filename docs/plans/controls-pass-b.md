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
| 15 | With a side panel open BACK and the arrows are covered | Drawn on top |
| 16 | The enemy fleet list leaves out a half visible fifth row | Drawn cut |
| 17 | A game loaded in the same session goes back to the start view | The map stays where it was |
| 18 | Personnel, after going Espionage, Leaders, Espionage: RECRUIT THIS SPY TYPE stays lit | Greyed (on first opening it is lit in both) |
| 19 | Ctrl+A in a name field (Save Game's) types "a" | Nothing |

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
