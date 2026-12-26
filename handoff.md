# Handoff: the weight of the text (row 7.14), 2026-12-25

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoffs before
([the encyclopedia's lists](docs/handoffs/encyclopedia-lists/handoff.md),
[late saves](docs/handoffs/late-saves/handoff.md),
[the opening movies](docs/handoffs/startup-movies/handoff.md),
[resizing the window](docs/handoffs/window-resize/handoff.md),
[SHIP DESIGN's ship](docs/handoffs/ship-design-preview/handoff.md),
[a planet taken by invasion](docs/handoffs/conquered-planet/handoff.md),
[os error 997](docs/handoffs/net-os-error-997/handoff.md),
[computer players' races](docs/handoffs/computer-players-races/handoff.md),
[attacks and relations](docs/handoffs/attacks-and-relations/handoff.md),
[scrolling panes](docs/handoffs/scroll-pane-heights/handoff.md),
[building names](docs/handoffs/building-tag-names/handoff.md),
[the Senate's start](docs/handoffs/senate-start/handoff.md),
[orbital stations](docs/handoffs/orbital-details/handoff.md),
[a lost defence](docs/handoffs/lost-defence-sitrep/handoff.md),
[star names](docs/handoffs/star-names-lost-contact/handoff.md),
[stray marks](docs/handoffs/diplomacy-stray-marks/handoff.md),
[the gift's message](docs/handoffs/gift-message/handoff.md),
[battles called off](docs/handoffs/called-off-battles-network/handoff.md),
[the wheel](docs/handoffs/wheel-distance/handoff.md),
[first contact](docs/handoffs/first-contact/handoff.md),
[DEA figures](docs/handoffs/dea-output-figures/handoff.md)) still stand for
what they list under "Left", as do the older ones they name.

## What this thread did

Plan, outcome and measurements: [`docs/plans/text-weight.md`](docs/plans/text-weight.md). How
the original draws its letters: [`ui-layouts.md`](docs/reverse-engineering/ui-layouts.md),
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
