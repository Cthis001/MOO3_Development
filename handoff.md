# Handoff: scrolling text panes are as tall as the original's (row 7.14), 2026-12-25

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoffs before
([buildings shown by a cut code](docs/handoffs/building-tag-names/handoff.md),
[who starts in the Senate](docs/handoffs/senate-start/handoff.md),
[an orbital's details](docs/handoffs/orbital-details/handoff.md),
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

Plan and cause: [`docs/plans/text-pane-heights.md`](docs/plans/text-pane-heights.md).
Rule: `ui-layouts.md`, "Text heights".

* A short Master's note ("Your Home Solar System") fits its box, with no scroll
  bar. The letters were the right size all along; the box was a line short.
* Technology's Information list is 392 tall for System Stock Exchange, as the
  original's (it was 383), so the wheel takes it a little further.
* The figures under a technology's description are set in by two blanks.
* Every other scrolling text already went by the original's height.

## Left

* QA read the Information pane as one line short after 3 notches and two after
  6. This fixes 4 and 9 pixels of it (a line is 12). QA should look again: 6
  notches reach the end of System Stock Exchange in both games.
