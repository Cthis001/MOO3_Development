# Solid lines on the HISTORY graph, and two small items (row 7.14)

2026-12-28. QA of build 122077ed: at 1280 by 800 the lines of the Victory
screen's HISTORY graph are dashed. They are solid in the original and were
before PR 714. Drawing only: no turn rule, protocol or save change. PR 714's
grid stays as it is.

## Plan

1. Reproduce at 1280 by 800 and find the cause.
2. A test that draws a line at many window sizes and fails on a gap; then the fix.
3. Of the report's three small items, fix those that are quick and certain:
   the edge of the Selected Item picture, the sixth line of a leader's
   description, Celox V's Tax Income.
4. Pictures at several window sizes, all checks, PR, merge on green.

## Found

| Item | Cause | Port |
|---|---|---|
| Dashed lines | The graph is drawn a column at a time. At 1280 by 800 a column of the original's is 1.33 pixels wide; its place and its width were rounded each by itself, so one pixel in four stayed empty | A column goes from its own rounded edge to the next one's |
| Picture's edge | With nothing picked the original shows `pic_techwidget`, black with a white edge; the port filled the box black | The same picture |
| Sixth line | The description starts a pixel down in its box, and was cut a box's height below that, over the box's edge. The original cuts it at the box's foot (seen in the running original, turn 100 save) | Cut at the box's foot, for every text and list that scrolls |
| Tax Income 1171 and 1172 | Not looked into: QA's Trilarian turn 41 save is not on this PC | Left |
