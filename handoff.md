# Handoff: a lost defence in the SitRep (row 9.48), 2026-12-25

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoffs before
([star names](docs/handoffs/star-names-lost-contact/handoff.md),
[stray marks](docs/handoffs/diplomacy-stray-marks/handoff.md),
[the gift's message](docs/handoffs/gift-message/handoff.md),
[battles called off](docs/handoffs/called-off-battles-network/handoff.md),
[the wheel](docs/handoffs/wheel-distance/handoff.md),
[first contact](docs/handoffs/first-contact/handoff.md),
[DEA figures](docs/handoffs/dea-output-figures/handoff.md)) still stand for
what they list under "Left", as do the older ones they name.

## What this thread did

Plan and outcome:
[`docs/plans/lost-defence-sitrep.md`](docs/plans/lost-defence-sitrep.md).

* "Terrible defeat ... Allied Casualties: 0 percent" when a colony ship is
  turned back from a planet under attack is the original's own (bug 179). QA
  should not report it again.
* The original writes no SitRep line for how a ground battle ends. Nor does the
  port.
* Fixed: an empire with planets at the star now hears of a battle its ally's
  ships fought away from them, and the casualties round as the original's.

## Left

* All of this is read in the program and played in the port. Nobody has a
  picture of the original showing the line with 0 percent.
* When two battles of one turn both turn a colony ship back, the port lists the
  two "blocked" lines first and then both results; the original puts each
  result after its own (`0x468970`). Not changed.
* `moo3-headless --load` cannot open a game whose difficulty or specials are not
  the defaults ("another build or other rules"): it does not read those
  settings from the save. The client does. This thread worked round it.
