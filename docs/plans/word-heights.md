# Words stand at the original's height on every screen (row 7.14, QA 336)

2026-12-27. PR 693 lifted every 8 and 12 point text with a round letter by a
pixel. QA set ten screens beside the original at 800 by 600: some words came
right, some are now a pixel high, some were and are a pixel low. So one more
rule is missing.

## Plan

1. For each word QA lists: its layout, font, size, rect and flags, and the
   letters in it.
2. Read in the running original how high it holds each of these texts to be
   (its cache of drawn texts, `0x75dcc0`) and where it puts them, and set both
   against the port's figures. That tells a wrong letter height from a wrong
   place.
3. Find the rule in the code: the letter's height (`0x75d470`), or the rounding
   of the text's place (`0x72d240`, `0x75e0a0`).
4. Follow the rule in the port, for all texts, with the original's figures as a
   test that fails first.
5. Picture every screen on QA's list in both games and compare each word; the
   ship design list must stay as it is.
6. Write-up in `ui-layouts.md`, the plan's row, the handoff; checks; PR; merge
   once Windows and Linux pass.

Drawing only: no turn rule and no protocol change.

## Outcome

QA's list has one cause, and four smaller ones came out of the comparison.

1. **Whole pixels of which screen.** The original cuts a text's height to whole pixels of its 800 by
   600 screen (`0x75e0a0`). The port did so in the window's pixels. QA plays it at 1280 by 800 and
   shrinks the picture, so words landed up to a pixel off, up or down by their size and place. The
   old build shows QA's list at 1280 by 800 and none of its first ten words at 800 by 600.
2. **Room over a centred word** is cut to a whole pixel (`0x72d807`), not rounded: 18 of 18.5 over
   FINANCE, 19 of 19.5 over TECHNOLOGY, 5 of 5.5 over BILLS. My first build rounded a half to the
   even pixel, which is right for FINANCE and wrong for TECHNOLOGY.
3. **Greyed buttons** move what lies on them 1 right and down where their flags have `0x10`
   (`0x734790`, `0x734620`), such as RECALL AGENTS.
4. **The encyclopedia**: the pressed one of its two buttons moves its words 2 right and down
   (`0x4b7a50`), and its list's rows have a y offset of -1 the port had left out.
5. **FLEETS**: the buttons under the list go to 0, 0 of their spot (`0x515a70`), not to their
   layout's own 1, 1.

Measured by `words.py`: each word of the original's own queue of texts, found again in the port's
picture. Words it cannot tell are "unsure" (small or faint ones).

| Build | Window | Right | Unsure | Off |
|---|---|---|---|---|
| after | 800 by 600 | 1168 | 174 | 3 |
| after | 1280 by 800 | 1070 | 269 | 6 |

All that are still off are star names on the galaxy map, 2 up and 3 left alike: where the map
stands. ADD ITEMS TO SHIP (unsure at 800 by 600) was compared by eye. The CURRENT DESIGNS list is as
it was.
