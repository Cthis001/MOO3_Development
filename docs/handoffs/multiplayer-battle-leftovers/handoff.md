# Handoff: battles in a network game (rows 8.1 and 8.2), 2026-12-29

Moved here from the root when the next thread replaced it.

## What this thread did

[Plan and outcome](../../plans/multiplayer-battle-leftovers.md). Each rule was read in the original's code first.

* **A player who only watches a battle of a network game sees no health bars**, whether or not they have a side in it. In control
  they do, and so does a watcher in a game alone.
* **SPACE does not pause a network battle.** It presses the command panel's button under the pointer, as the original's does
  anywhere. In a game alone the port's own pause stays.
* **"WAITING ON OTHER COMBATS"** shows on a battle that shares a task force with an earlier one, until that one is over: strengths
  "???", choices grey, no COMMIT. In a game alone too. CEDE ALL still commits it.
* **Two allies at a star with an enemy fight one battle together**; the port gave each its own. Protocol 97,
  `rules-97.moo3save`; earlier games keep the old rule (`PastRules::allies_battle_apart`).

## For QA, in two windows

One hosts, one joins, at war with each other, both with warships at one star.

* One takes Control Combat, the other Watch: bars only for the one in control. The panel at the bottom keeps its small ones.
* SPACE with the pointer on the field: the clock runs on in both windows. On GENERAL RETREAT: the retreat is called. In a one-player
  game SPACE still pauses.
* A computer empire hostile to both at the same star: the second row reads WAITING ON OTHER COMBATS in both windows, takes no click,
  and opens for choices once the first battle is over. CEDE CONTROL AND COMMIT ALL ends the phase all the same.
* The two players allied against that computer empire: one row, both names under FRIENDLY PLAYERS, one battle.
* A ground battle between the two players (not touched here, never tested by QA).
* A save from before this build still loads.

## Left

* A side whose ships all got away from the first battle may still be counted in the next one's strength (seen once: "0 / 2", then
  "Allied Strength: 2"). The original leaves out a task force that got away (`0x471710`); not looked into.
* The original draws the order of battles that share task forces from a table; the port keeps the empires' order.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* `--battle` cannot go with a network game. This thread staged one with a scratch patch of `network_state` that both windows ran
  (`MOO3_RE/mp97/scratch2.py`, then `run5.py war` or `run5.py allies`); it is not in the repository.
* A computer empire has no warships on turn 0. The scratch patch gives it a planet at the star instead.
