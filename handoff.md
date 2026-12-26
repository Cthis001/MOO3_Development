# Handoff: a planet taken by invasion (rows 8.2, 9.48), 2026-12-25

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoffs before
([os error 997](docs/handoffs/net-os-error-997/handoff.md),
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

Plan and outcome:
[`docs/plans/conquered-planet-reports.md`](docs/plans/conquered-planet-reports.md).

* MILITARY INFO's "Total Army Strength: 7" is the number of units and the Combat
  Scheduler's 67 their strengths added up, in the original too (bug 181). QA
  should not report it.
* The original has no SitRep line for a planet gained or lost by conquest,
  for either side. QA should not report that either.
* Fixed: on the turn of the conquest the port rolled the planet's unrest for the
  winner and told it. The original leaves every region at Unrest2 and says
  nothing. A planet taken with nobody left on it now stays the winner's until
  the next turn. Network protocol 43; saves of build 42 load by its rules
  (`PastRules::fallen_settle_at_once`).

## Left

* This is read in the program. No save or picture of the original after a
  conquest was at hand; an autosave of the turn after one would settle it (every
  region at Unrest2).
* The port still hands the planet over in the battle, the original at the end of
  the turn. So that turn's income and growth there are the new owner's in the
  port ([ground-combat.md](docs/reverse-engineering/ground-combat.md), "Whose
  region is it").
