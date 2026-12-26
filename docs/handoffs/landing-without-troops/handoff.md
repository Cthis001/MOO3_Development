# Handoff: landing with no troops left (part of row 8.2), 2026-12-26

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](../../project-plan.md). The handoffs before
([the Senate's percent signs](../senate-percent-signs/handoff.md),
[the long game's money](../long-game-money/handoff.md),
[FOREIGN MATRIX](../matrix-declared-wars/handoff.md),
[an empire fallen to revolt](../empire-fallen-to-revolt/handoff.md),
[AUTO-BUILD](../auto-build-capacity/handoff.md),
[the Finance figures](../finance-figures/handoff.md),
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

Plan and findings: [`docs/plans/landing-without-troops.md`](../../plans/landing-without-troops.md).

* ORBITAL ATTACK offers LAND TROOPS and LAND ALL TROOPS only when a task force with troops
  has a ship left, as the original does. No ground battle of 0 units opens any more.
* Troops aboard ships lost in a space battle go as the turn ends, not right after the
  battle. So AI Control, and every computer empire, can still land the troops of a transport
  that was shot down: the original's own fault, kept as bug 186
  ([original-bugs.md](../../original-bugs.md)).
* The defender's 9 units that showed as 0/0 are militia, the sixth line of the list, below
  the rows in view. The original's list has the same order. Nothing changed there.
* Protocol 49, `PastRules::troops_die_with_ships`, `rules-49.moo3save`.

## Left

* Bug 186 was read from the code. No save of the original at hand shows troops landing from
  a lost transport.
* The original ends a task force with an order once its last transport is lost, though
  escorts live ([ships-and-task-forces.md](../../reverse-engineering/ships-and-task-forces.md),
  "Not ported"). The port still does that for sabotage only.
