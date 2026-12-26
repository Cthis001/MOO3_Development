# Handoff: the encyclopedia's links and list (row 9.30), 2026-12-25

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](../../project-plan.md). The handoffs before
([late saves](../../handoffs/late-saves/handoff.md),
[the opening movies](../../handoffs/startup-movies/handoff.md),
[resizing the window](../../handoffs/window-resize/handoff.md),
[SHIP DESIGN's ship](../../handoffs/ship-design-preview/handoff.md),
[a planet taken by invasion](../../handoffs/conquered-planet/handoff.md),
[os error 997](../../handoffs/net-os-error-997/handoff.md),
[computer players' races](../../handoffs/computer-players-races/handoff.md),
[attacks and relations](../../handoffs/attacks-and-relations/handoff.md),
[scrolling panes](../../handoffs/scroll-pane-heights/handoff.md),
[building names](../../handoffs/building-tag-names/handoff.md),
[the Senate's start](../../handoffs/senate-start/handoff.md),
[orbital stations](../../handoffs/orbital-details/handoff.md),
[a lost defence](../../handoffs/lost-defence-sitrep/handoff.md),
[star names](../../handoffs/star-names-lost-contact/handoff.md),
[stray marks](../../handoffs/diplomacy-stray-marks/handoff.md),
[the gift's message](../../handoffs/gift-message/handoff.md),
[battles called off](../../handoffs/called-off-battles-network/handoff.md),
[the wheel](../../handoffs/wheel-distance/handoff.md),
[first contact](../../handoffs/first-contact/handoff.md),
[DEA figures](../../handoffs/dea-output-figures/handoff.md)) still stand for
what they list under "Left", as do the older ones they name.

## What this thread did

Plan and cause: [`docs/plans/encyclopedia-lists.md`](../../plans/encyclopedia-lists.md).
All three differences of QA's 2182f81 report were read in the original's
program and are now the same in the port.

* See Also links stand one a line, without commas.
* The contents list ends 4 pixels into its top row, not 6, and a row's words
  start where the original's do, so the top row is whole.
* SUBJECT INDEX stays as far down as TABLE OF CONTENTS was, and the other way
  round. From the end of the contents it is empty, as in the original (bug 183).

## What QA should look at

KLACKON turn 200, ENCYCLOPEDIA, beside the original, 800 by 600:

1. Technology Overview: three links under See Also, one a line. Each opens its
   topic.
2. TABLE OF CONTENTS to the very end: the top row, "Great War: Act One", is whole.
3. From there SUBJECT INDEX: an empty list, its thumb at the foot. One click on
   the up arrow, or one notch of the wheel, brings the index's last rows. A
   click on the track over the thumb goes up by a box from the empty place, to T
   to W.
4. The contents scrolled only part of the way, then SUBJECT INDEX: it opens in
   the middle, not at A. FIND IT always starts at the top.

## Left

* The pictures checked were the port's own and QA's; the original was not run.
  Step 3's arrow, wheel and track are read from the program, not watched.
* Read, not changed: after FIND IT the original lights no row for the topic
  shown until one is picked (`0x4b7890`, `0x4b7ee0`); the port lights it if it is
  listed.
