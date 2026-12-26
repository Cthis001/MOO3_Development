# Handoff: a planet taken by invasion (rows 8.2, 9.48), 2026-12-25

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](../../project-plan.md). The handoffs before
([os error 997](../net-os-error-997/handoff.md),
[computer players' races](../computer-players-races/handoff.md),
[attacks and relations](../attacks-and-relations/handoff.md),
[scrolling panes](../scroll-pane-heights/handoff.md),
[building names](../building-tag-names/handoff.md),
[the Senate's start](../senate-start/handoff.md),
[orbital stations](../orbital-details/handoff.md),
[a lost defence](../lost-defence-sitrep/handoff.md),
[star names](../star-names-lost-contact/handoff.md),
[stray marks](../diplomacy-stray-marks/handoff.md),
[the gift's message](../gift-message/handoff.md),
[battles called off](../called-off-battles-network/handoff.md),
[the wheel](../wheel-distance/handoff.md),
[first contact](../first-contact/handoff.md),
[DEA figures](../dea-output-figures/handoff.md)) still stand for
what they list under "Left", as do the older ones they name.

## What this thread did

Plan and outcome:
[`docs/plans/conquered-planet-reports.md`](../../plans/conquered-planet-reports.md).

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
  port ([ground-combat.md](../../reverse-engineering/ground-combat.md), "Whose
  region is it").
