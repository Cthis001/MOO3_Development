# Handoff: AUTO-BUILD over the hull's capacity (part of row 8.7), 2026-12-26

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](../../project-plan.md). The handoffs before
([the Finance figures](../finance-figures/handoff.md),
[the computers' wars and spies](../computer-wars-and-spies/handoff.md),
[CREATE GAME after a cancelled resume](../cancelled-resume/handoff.md),
[the turning cruiser](../turning-cruiser/handoff.md),
[rebel planets](../rebel-planets/handoff.md),
[sliding panels](../sliding-panels/handoff.md),
[the menu screens](../menu-small-differences/handoff.md),
[parity floors](../parity-floors/handoff.md),
[the weight of the text](../text-weight/handoff.md),
[the encyclopedia's lists](../encyclopedia-lists/handoff.md),
[late saves](../late-saves/handoff.md),
[the opening movies](../startup-movies/handoff.md),
[resizing the window](../window-resize/handoff.md),
[the turning ship](../ship-design-preview/handoff.md),
[a planet taken by invasion](../conquered-planet/handoff.md),
[os error 997](../net-os-error-997/handoff.md),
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

Plan and outcome: [`docs/plans/auto-build-capacity.md`](../../plans/auto-build-capacity.md).

* cthis saw AUTO-BUILD make designs over the hull's capacity. There were two causes.
* The port's own, fixed: when the mission's weapon is not known (Planet Destroyer),
  AUTO-BUILD kept the design that was there, whose parts can be too much for a smaller
  size. It now shows the hull with its engine, armour and shields, as the original does
  (`designer::shown_design`).
* The original's own, kept (bug 185): with the Stealth box ticked, a colony pod,
  outpost, troop pod or scanner goes in even when it is too large for the hull.
* No turn rule, order or save changed: the computers use `auto_design`, untouched.

## Left

* cthis was asked whether AUTO-BUILD should go to the smallest hull that fits with the
  Stealth box ticked too, as the port does with it unticked (bug 185).
* When AUTO-BUILD takes a larger hull than picked, the size box still names the picked
  one. The original never changes the hull, so it has no answer for this.
