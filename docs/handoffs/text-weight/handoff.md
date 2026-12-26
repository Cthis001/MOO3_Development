# Handoff: the weight of the text (row 7.14), 2026-12-25

Status lives in [`docs/project-plan.md`](../../project-plan.md).

## What this thread did

Plan, outcome and measurements: [`docs/plans/text-weight.md`](../../plans/text-weight.md). How
the original draws its letters: [`ui-layouts.md`](../../reverse-engineering/ui-layouts.md),
"How a text is put on the screen".

* The original draws each text twice over itself where it is lighter than what is under it, and
  starts its letters on a whole pixel. The port drew it once and anywhere, so light text was
  10 to 18% too thin and soft. It does the same now, in every text.
* Larger windows keep the same weight.
* Text widths, line breaks and rows are as before. The ink sits up to a pixel higher and
  further left, where the original has it.

## What QA should look at

Compare at 800 by 600, and once in a large window:

* White on dark: GAME OPTIONS' labels, CHOOSE PLAYER RACE, FINANCE's Policy Options.
* Black on light, which should not have grown bolder: GAME OPTIONS' value boxes, the
  species buttons, EMPIRE's texts.
* Coloured words: the main menu, the galaxy map's star names, the green and red figures.
* Text that fades or is greyed, underlined links in the SitRep, and text cursors.

## Left

* The original's letters are fitted to its large pixels by its font code (hinting). The port's
  are not, which can move an edge by a quarter pixel.
* Black thin text in a window twice as large has 90% of the original's ink ("Don't
  remind"), as it had before.
