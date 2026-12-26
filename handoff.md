# Handoff: the computers' wars and spies (row 7.4), 2026-12-26

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoffs before
([a cancelled resume](docs/handoffs/cancelled-resume/handoff.md),
[the turning cruiser](docs/handoffs/turning-cruiser/handoff.md),
[rebel planets](docs/handoffs/rebel-planets/handoff.md),
[sliding panels](docs/handoffs/sliding-panels/handoff.md),
[the menu screens](docs/handoffs/menu-small-differences/handoff.md),
[parity floors](docs/handoffs/parity-floors/handoff.md),
[the weight of the text](docs/handoffs/text-weight/handoff.md),
[the encyclopedia's lists](docs/handoffs/encyclopedia-lists/handoff.md),
[late saves](docs/handoffs/late-saves/handoff.md),
[the opening movies](docs/handoffs/startup-movies/handoff.md),
[resizing the window](docs/handoffs/window-resize/handoff.md),
[the turning ship](docs/handoffs/ship-design-preview/handoff.md),
[a planet taken by invasion](docs/handoffs/conquered-planet/handoff.md),
[os error 997](docs/handoffs/net-os-error-997/handoff.md),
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

Plan and outcome: [`docs/plans/computer-wars-and-spies.md`](docs/plans/computer-wars-and-spies.md).

* Counted the computers' wars, peace, treaties, trade and spies against the
  original's long game, one turn from each of its saves and turns 30 to 100 played
  through (`crates/moo3-sim/tests/war_spy_compare.rs`, four `--ignored` tools).
* Five differences were rules, and are fixed (`PROTOCOL` 46, one switch,
  `PastRules::before_seen_stances`): the stance a computer's military last saw is read
  from an original save; a computer relaxes a war-like border now and then; sanctions
  raised to an embargo weigh as an embargo; the New Orions, and senate members asked by
  an isolated empire, answer only peace offers; a spy office weighs the risk of an
  empire met on a lower empire's turn at once.
* The rest is dice: from one turn to the next every change of stance or trade comes as
  often as in the original.

## Left

* The war score at war rises faster than the original's (1.61 a turn against 1.28). It
  comes from battles, which row 8.1 has.
* A failed war check's `FailMods` stay out, as cthis decided (U-25).
* When comparing the long game's saves, match empires by name: a new empire at turn 67
  moves the later ones' numbers up by one.
