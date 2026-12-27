# The ship design list scrolls as the original's (row 7.14, QA 331)

2026-12-27. QA saw Shipyards > SHIP DESIGN > CURRENT DESIGNS scroll differently
in the original and the port, Hide Obsolete throw the list back to its top, and
the design's words sit a pixel low.

## Plan

1. Measure the list in the original itself on the KLACKON turn 200 save: arrow,
   track, wheel, filters, Hide Obsolete.
2. Set those figures against the port and the original's code.
3. Fix what differs, with the figures as a test.
4. Find why the words are a pixel low, and check other screens with the fix.
5. Check the save game list's wheel.

## What the original does (52 designs, 800 by 600)

| Pixels of the list above its box | Original | Port before |
|---|---|---|
| Presses of the down arrow | 91, 181, 271, 361, 451, 541, 631, 721, 793 | 90, 181, 271, ... 795 |
| Clicks on the track under the thumb | 91, 182, 273, 364 | 89, 178, ... |
| Notches of the wheel | 361, 721, 793, then one back 433 | 361, 723, 795 |

* It scrolls by the height of the rect that holds list and bar (`SCRRHOOK`, 91),
  not of the box inside its edge that cuts the rows (89). The bar is 89 high.
* A row's place is cut to a whole pixel, so a list 90.1 up shows as 91.
* It does cut rows; an earlier note that it always showed whole ones was wrong.
* The thumb stays where it is over Hide Obsolete and the filters. A filter that
  leaves few enough designs shows them from the top with grey arrows, and with
  ALL again the list is where it was, whatever was pressed meanwhile. Where a
  longer thumb would pass the end of the track it is pulled back, for good: from
  the end, Short Range Attack (11 designs) and back to ALL leaves 546.

## The words a pixel low

FreeType measures a letter by the whole pixels its outline touches (`0x75d470`),
and the original draws letters four times too large. In the 12 point condensed
font a flat capital is 34.75 of these pixels high and a round one 35.14, so 35 and
36. A text starts at its base line less its height cut to shown pixels
(`0x75e0a0`): 8 for "ALL", 9 for "Cost". The port measured the pixels that are on, 35
for both. So every 8 and 12 point text with a C, S, G, O or the like was a pixel
low, on every screen. `Face::draw` keeps the whole box now. At 10 points a tail ("g") may then
reach a row under the line, so a picture can be a row higher than its line;
`Painter::line_high` keeps the lines as far apart as before.

## The save game list

Not different. The original's wheel cuts rows there too: with 19 saves, 78, 155,
233 pixels and 394 at the end. Whether a notch lands on a whole row depends on how
many saves there are.
