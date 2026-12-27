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
