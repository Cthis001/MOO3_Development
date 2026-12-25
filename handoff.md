# Handoff: an orbital station's details (row 7.14), 2026-12-25

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoffs before
([a lost defence](docs/handoffs/lost-defence-sitrep/handoff.md),
[star names](docs/handoffs/star-names-lost-contact/handoff.md),
[stray marks](docs/handoffs/diplomacy-stray-marks/handoff.md),
[the gift's message](docs/handoffs/gift-message/handoff.md),
[battles called off](docs/handoffs/called-off-battles-network/handoff.md),
[the wheel](docs/handoffs/wheel-distance/handoff.md),
[first contact](docs/handoffs/first-contact/handoff.md),
[DEA figures](docs/handoffs/dea-output-figures/handoff.md)) still stand for
what they list under "Left", as do the older ones they name.

## What this thread did

Plan and outcome:
[`docs/plans/orbital-details.md`](docs/plans/orbital-details.md).

* MILITARY INFO's SPACE list shows an orbital's (and any ship's) hull size and
  its speed inside a system, as the original does: OrbCruIF209 reads Cruiser and
  168. Only the display was wrong. The design and the battle already had the
  right class and speed.
* The PLANETARY BASES paragraphs running over each other is the original's own
  (bug 180), and the port now does the same. QA should not report it.
* The white frames round pictures are drawn, in the star system's FORCES, in
  MILITARY INFO's SPACE list and round FINANCE's Budget picture.

## Left

* How an orbital moves in a battle was not traced against the original. Its
  speed is kept and used; whether the original lets a station move with it is
  not known. No battle rule was changed.
* The two drawing rules (a frame over its pictures, lines past a rect's bottom)
  hold for every screen. Pictures of 18 screens before and after differ only
  where meant. Not looked at: the end of the game, a player's colour menu,
  battle's list of forces, diplomacy's portraits.
* Ship Design's panel for an orbital was read in the port only, not compared
  with the original.
