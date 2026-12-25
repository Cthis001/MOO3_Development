# Handoff: attacks and diplomatic relations (row 8.4), 2026-12-25

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoffs before
([scrolling panes](docs/handoffs/scroll-pane-heights/handoff.md),
[buildings' names](docs/handoffs/building-tag-names/handoff.md),
[the Senate's start](docs/handoffs/senate-start/handoff.md),
[an orbital's details](docs/handoffs/orbital-details/handoff.md),
[a lost defence](docs/handoffs/lost-defence-sitrep/handoff.md),
[star names](docs/handoffs/star-names-lost-contact/handoff.md),
[stray marks](docs/handoffs/diplomacy-stray-marks/handoff.md),
[battles called off](docs/handoffs/called-off-battles-network/handoff.md),
[first contact](docs/handoffs/first-contact/handoff.md)) still stand for what
they list under "Left", as do the older ones they name.

## What this thread did

Plan and outcome: [`docs/plans/attacks-and-relations.md`](docs/plans/attacks-and-relations.md);
the rules: "Attacks and relations" in
[`diplomacy.md`](docs/reverse-engineering/diplomacy.md).

* What QA saw is the original's rule: only a non-aggression pact, an alliance or
  enforced peace stops a fight. With Diplomatic Channels or a Trade Agreement
  the player and computer empires may attack, and no attack declares war or ends
  an agreement. The original's own saves show trade partners fighting for turns.
* One thing differed: a battle keeps a war from lapsing in the original. The
  port's wars lapsed while they were fought, as QA's with the Githi did.
* `PROTOCOL` is 42. Older saves load and play their turns by the old rule.
  How battles are fought did not change.

## Left

* The port's own click on an enemy planet on the star system screen lands troops
  only at war (`main_screen::attack_order`), though the rule allows it without a
  treaty. The original has no such click; its landings are in the bombardment
  phase, which works at any relation that lets the two fight.
