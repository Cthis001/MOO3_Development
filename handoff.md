# Handoff: buildings shown by a cut code (row 7.14), 2026-12-25

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoffs before
([the Senate's start](docs/handoffs/senate-start/handoff.md),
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

Plan and cause: [`docs/plans/building-tag-names.md`](docs/plans/building-tag-names.md).

* "PlanetCm" is the Planetology Complex. Every building whose code is not
  exactly eight letters had the same fault (Weather and Mints as well as the
  nine-letter ones). They show their name, picture and words in the build lists,
  the queues, REGIONS AND STRUCTURES, the PLANETS list and the SitRep.
* The original does not have the fault (read in its program, not watched).
* The building always worked: it is built, stands and cleans half as much again
  for the same money. No rule, order, protocol or save changed, and QA's save of
  build af87294 shows the right name when opened.

## Left

* Any new screen that names a building from its tag should use
  `Names::tech_name` or `Names::tech_id`, not the tag's letters.
