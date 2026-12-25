# Handoff: star names after contact is lost (row 7.14), 2026-12-25

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](../../project-plan.md). The handoffs before
([stray marks](../diplomacy-stray-marks/handoff.md),
[the gift's message](../gift-message/handoff.md),
[battles called off](../called-off-battles-network/handoff.md),
[the wheel](../wheel-distance/handoff.md),
[first contact](../first-contact/handoff.md),
[DEA figures](../dea-output-figures/handoff.md)) still stand for
what they list under "Left", as do the older ones they name.

## What this thread did

Plan and outcome:
[`docs/plans/star-names-lost-contact.md`](../../plans/star-names-lost-contact.md).

* The port is right and no code changed. The original also takes a star's name
  off the map when contact with its holder is lost, unless the player has
  explored the star, and gives it back when contact returns.
* QA should not report this again. A name that goes from a star the player
  **has** explored would be a fault.

## Left

* This is read in the program. Nobody has a picture of the original losing
  contact.
