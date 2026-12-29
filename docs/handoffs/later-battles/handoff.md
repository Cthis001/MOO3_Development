# Handoff: a star's later battles in one turn (row 8.1), 2026-12-29

## What this thread did

[Plan and outcome](../../plans/8.1-later-battles.md). The question was whether a fleet gone after a star's first battle
still counts in the strength shown for the second. In the original it does (bug 220, kept), and the port now shows the same.

* **Strengths shown** are counted once, before the star's first battle. After a battle its row has what is left and what was
  brought, "0 / 2" for a fleet an earlier battle cost.
* **The battle itself** is fought without them. The port let ships that had got away from the first battle fight in the
  second; the original does not. Protocol 99, `rules-99.moo3save`; earlier games keep the old rule
  (`PastRules::later_battles_anew`).
* **Missions** of the computer for all battles are chosen before the first, as in the original, not after it.

## Checked in both games

`kl206.gam` (KLACKON T206, `MOO3_RE/revolt98`), END TURN, Tania's two battles committed one after the other. Both games: KLACKON
2 / 2 against Trghugu 0 / 8, and 1 against Choralax 0. No fleet that fights in both battles was lost in the first here, so this
does not show bug 220 itself: that is read in the original's code and tested in the port, not watched.

## For QA

A star with two battles of one fleet of ours, the fleet lost in the first: the second should still show it in the strength
brought, and end "0 / N", in both games.

## Left

* The differences the [last thread](../last-turn-battles/handoff.md) listed in this save are not explained by this
  one and are still there: Enemy Strength at Solocka 0 (the original 1), the order of Tania's rows, fewer planets to bombard.
  At Solocka the original also starts on Assault Planet, the port on Defend Planet, perhaps from the same cause.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* `Scheduled::strength` is not what fights: `BattleRecord::ships` is. After a star's first battle the two differ.
