# Plan: areas in progress under INCOME SOURCES (row 7.14)

QA (2026-12-28, build 97f82d0d), the Ithkul save of turn 6, Nasak IV's ECONOMICS panel: the original lists Government x 1 IP
(in progress) beside its four built rows (food 2, mining 4, industry 3, research 1). The port left the Government row out.

## Steps

1. Read which kinds the original's lists leave out, in which panel.
2. A test over every kind of area, built and queued, in the small and the larger panel; see it fail.
3. The change, then a picture of the save before and after.

## Outcome (2026-12-28)

**A fault of the display.** `0x5780e0` draws one list and is told whether to leave out government, recreation and spaceports.
`0x578540` calls it three times: the small panel's built list with that on, the larger panel's built list and both panels'
list in progress with it off. The port left them out of the small panel's list in progress too.

| Kind | Small, built | Small, in progress | Larger, both lists |
|---|---|---|---|
| Food, mining, industry, research, military | shown | shown | shown |
| Government, recreation | left out | shown (**was left out**) | shown |
| Spaceport | left out | left out | left out |

So recreation had the same gap and military had none. A spaceport never shows: with the flag off the loop still ends at kind 7.
On QA's save the port now shows the original's five rows.
