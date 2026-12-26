# Handoff: the long game's money (part of row 7.4), 2026-12-26

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](../../project-plan.md). The handoffs before
([FOREIGN MATRIX](../matrix-declared-wars/handoff.md),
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

Plan, figures and evidence: [`docs/plans/long-game-money.md`](../../plans/long-game-money.md).

* Five rule differences fixed, one `PROTOCOL` (48) and one past rule
  (`PastRules::before_prompt_footing`): who works a planet's moons, the kept cost
  of clearing specials, last turn's spy money in the military's band, the war
  footing from this turn's border policies, and which planet is last for the
  research room.
* The long game's gross income now matches the saves as often as the port's own
  dice match each other, and the treasury nearly so. The gap is closed.
* `crates/moo3-sim/tests/money_causes.rs` measures it: each turn 16 times with
  other dice, every figure beside the save's. Compare a figure with how often two
  runs agree, not with 654.

## Left

* Row 7.4: the firing cadence and strike bombardment power, with row 8.1.
* Two things not explained, in the plan's "What is left": money the New Orions
  get in turns 90 to 99, and two turns when an empire's upkeep is 4% off. Also
  where the exe counts spy money in the military's band.
