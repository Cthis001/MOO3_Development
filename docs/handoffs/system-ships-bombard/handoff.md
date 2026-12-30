# Handoff: Urna I is bombed every turn (row 9.99), 2026-12-29

Status lives in [`docs/project-plan.md`](../../project-plan.md).

## What this thread did

[Plan and figures](../../plans/system-ships-bombard.md). A missing rule, not chance: an empire's **system ships** are an ordinary task
force in a battle, and bomb the planet it won with the rest. The empire next door at Urna has six and no fleet, and bombs Urna I with
them every turn. The port won the same battle at the same planet, but bombed with a strength of 0.

Urna I is now struck on all 8 turns of the replays, and in 5 or 6 of them (dice) as many people die as in the original, to the last
digit. Protocol 108, `rules-108.moo3save`; earlier games keep the old rule (`PastRules::system_ships_hold_fire`).

It explains none of the other 34 of 104 in the long game: 29 of those are revolts and 5 are battles.

## For QA

From `qaB70_empty_planet_t221.gam`, only END TURN: the people of Urna I go down every turn in both games. A person's system ships count too: after a
won assault with some of them in it, BOMBARD does more than the listed ships would.

## Left

* **Revolts at Ching** in the long game (turns 61 to 99): 28 planets and turns only in the original against 4 only in the port. That is
  no chance; the port's unrest there falls too soon.
* **Five battles** of the long game differ: Sol and Werawaug on turn 37, Proxima 46, Barnard 59, Ladon 95. Since protocol 107 the port
  also bombs Ching II on turns 92 and 93, the original does not.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* A planet's struck count tells what hit it: 4 in the next save is a battle or bombardment, 5 a revolt (after the count ran down).
* `TurnReport::schedule` has only a person's battles; look at `battles` and `attacks` for those between computers.
* `MOO3_RE/urna104`: `zz_urna.rs` compares both kinds over a folder of saves (`readme.txt`). The long game's saves were never
  loaded in between, so do not call `relist()` for them.
