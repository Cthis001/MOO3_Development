# Handoff: computer fleets that stay at a home star (rows 7.4, 7.8), 2026-12-30

## What this thread did

[Plan and outcome](../../plans/idle-fleets-at-home.md). Protocol 121 (120 went to another thread).

* **A computer fleet that sits at a player's home for many turns with "no combat occurred" is the original's own rule.** It was sent to attack,
  is too weak to assault the planet, blockades instead, and the planet's side defends: the battle is called off each turn. No war is needed.
  Of 3,878 attackers in the original's saves as many stay from one turn to the next as in the port, some for 40 to 60 turns.
* **So are 40 turns of attacks and bombardment by Neutral empires.** 22 new games of the original at QA's settings, no orders, to turn 80: attackers
  at the home on 21 turns a game (port 26, 96 games), bombardment on 15 (port 14), a Neutral fleet for up to 45 turns in a row (port 48).
  Those empires seldom declare war later: 1 of 20, port 10 of 97. PR 825 changed nothing here.
* **Under auto-run the port fought all of the player's battles.** The original cedes them, so they too may be called off, and it tells the
  player of battles at planets. Now the port does (`GameState::pairs_missions`, `PastRules::auto_run_battles_unpaired`): 207 battles called
  off against 203 in the original, 0 before.
* **Computers weigh the player's empire by the difficulty under auto-run too**, from the original's code. No save at hand is above Easy, so
  no figure shows it.

## For QA

Not a fault: enemy fleets at the home star turn after turn, with "no combat occurred" or with bombardment, at war or only Neutral. At Hard with no
orders it is anything from 0 to 50 turns of the first 80 in both games, so two games side by side will often differ. A game on auto-run now has such lines too, and lines about its planets.

## Left

* Six late turns of one game where the original's planet is "defended and lost" and the port's "had no defences", and 8 draws against 2:
  see the end of the plan.
* What the threads before left: fewer planets for the computers from turn 100 on, in
  [its handoff](../../handoffs/warships-in-task-forces/handoff.md), and turn 92 at Ching, in
  [its handoff](../../handoffs/ching-even-battle/handoff.md).
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* A save of the original played on with the player as a person is not an auto-run game: battles, orders and scouts differ. The measuring
  tests take `MOO3_AI=1` for auto-run.
* `crates/moo3-sim/tests/home_visits_compare.rs` has the measuring tests; their output and scripts are in `MOO3_RE/idle121`.
  `play/ball.sh FROM TO` there plays new games of the original without orders, six copies at a time (about 12 minutes a round), and `fin.py`
  makes the table.
