# Handoff: what the Econ AI spends beside a level set by hand (row 9.8), 2026-12-29

## What this thread did

[Plan and figures](../../plans/kept-share-clean-up.md). On QA's `qaB_raas_t5.gam` the Econ AI set Normal Economic Development to 17% in the
original and 12% in the port, with the same queue. A rule, not chance.

* **The clean-up of a level set by hand comes out of its own money.** The save keeps the person's military order (155 thousandths).
  Before the Econ AI shares out the rest it takes that order's clean-up off. The port took it for the whole 213 AU, 201 AU; the original
  only for the 122 AU they build with, 92.
* Only planets with a spending level of the person's still kept (12 turns) are touched. Protocol 106, `rules-106.moo3save`; earlier
  games keep the old rule (`PastRules::asked_clean_up_on_top`).
* **QA's other three colonies that differ are chance**: with other dice the port gives the original's exact figures.

## For QA

`qaB_raas_t5.gam` just loaded: Lesath IV has 17% development, 141 production points and 3 build turns in both games.

## Left

* The [bombing order's](../../handoffs/bombing-order/handoff.md) "Left" still stands.
* QA: unticking Planet Econ AI and saving did not keep it in the original, though another save opens unticked. Not looked at here.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* A kept order hides in the save: look at `kept_orders` first when only one planet's levels differ and the queue does not.
* `MOO3_RE/econ106`: `one.sh TAG` logs the split of the original as it loads a save (its copy, `orig/`, was deleted), `zz_econ.rs`
  prints the port's planets under many dice.
