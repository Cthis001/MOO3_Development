# Handoff: the ground battle's account tells who won in 1.3, 2027-01-02

Status lives in [`docs/project-plan.md`](../../project-plan.md) (row 10.23).

## What this thread did

[Plan](../../plans/ground-battle-result-1.3.md). Client only; a game of the original version reads as before.

* **The account's "result:"** (bug 240) says VICTORY, GAINED GROUND, STALEMATE, LOST GROUND or DEFEAT for the side its line is about
  (`ground_window::account`, words from `invasion::outcome`). The original's "Succeeded" is a fixed word for any plan; it never meant the plan's roll or
  the battle.
* **A refused counter-offer to a gift** says that the gift is taken back too (`counter.gift.0.*` in `ambassador_words.txt`).

## Checked

Unit tests only, with made-up battles and sheets. **Not seen in a window**: the cloud has no original files.

## For QA

A game of version 1.3, troops landed on an enemy planet, Control Combat, READY, and wait for the radio report to end.

1. Lose the battle: "Tactics: ...  result: DEFEAT" (or LOST GROUND if some troops hold on), "EnemyTactics: ...  result: VICTORY" (or GAINED GROUND).
2. Win it: the other way round.
3. Press DONE: the battle's row on the ground combat page has the same word as the "Tactics" line.
4. Defend a planet: the same two lines, from the defender's side.
5. Two players, one against the other: what is "Tactics" in one window is "EnemyTactics" in the other, with the same word.
6. The same battle in a game of the original version: both lines say "Succeeded".
7. 1.3: get a gift from another player, answer with a counter-offer, and let the giver refuse. The answer says that the gift is taken back, and neither thing
   arrives. Let the giver accept another: both arrive, and nothing is said of taking back. (Computers refuse every counter-offer to their gifts, so one
   computer's gift will do for the first half.)

## Don't reopen

* An attacker who moved nothing reads STALEMATE here, while the radio plays a losing line for the plan: both are meant (row 10.23).
