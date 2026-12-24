# Plan: the SitRep's list (row 7.14)

QA (build 16b6d14, KLACKON turn 200 played on) first reported that finished
buildings are not told, then withdrew it: they were further down. The list
hid that it goes on:

1. its scroll bar has no thumb;
2. a report that does not fit whole is left out, not cut at the box's foot;
3. it scrolls on until only the last report is left at the top.

Steps:

1. Check the reports themselves against the original's saves of turns 201 to 205.
2. Move the list by pixels with the bar traced for the Senate
   (`scroll_bar::Bar`, `0x706c10`, `0x706950`), cut at its box.
3. End it at its last report: 5 pixels between reports, none after the last
   (`0x457190`). A failing test first.
4. Look at it with the real files on turns 202 and 204 (done: thumb, cut
   reports, an arrow, the track and the end are as the original's), then merge.

## Outcome (2026-12-24)

The reports are right. One turn from each of the original's saves, the
player's finished constructions (port / original's next save):

| Turn | `ConstructionComplete` | `MiltConstructionComplete` |
|---|---|---|
| 201 | 8 / 8 | 16 / 13 |
| 202 | 6 / 6 | 12 / 9 |
| 203 | 6 / 7 | 17 / 17 |
| 204 | 2 / 3 | 12 / 11 |
| 205 | 9 / 10 | 18 / 16 |

The military queue's three more on turns 201 and 202 are not traced.
