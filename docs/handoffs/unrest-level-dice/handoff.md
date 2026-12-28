# Handoff: a planet's unrest level is a roll of dice (row 9.8), 2026-12-28

## What this thread did

[Plan and outcome](../../plans/unrest-levels.md). No turn rule, save or protocol changed: 82 is still free.

* QA's difference (unrest 25 in both games, Level 1 in the original, Content in the port) is chance. Each region rolls
  its own dice against `UnrestCheck`; the original's save has two regions of six at Level 1, all six at 25.18.
* With other dice the original says Content 9 times of 9 at 25, and at 57 it gives the levels as often as the port.
* The turn after, from the original's save with regions at Levels 1 and 2, the homeworld's unrest and the empire's
  gross product, taxes and treasury are exact.
* New measuring tool: `crates/moo3-sim/tests/unrest_dice.rs`.

## Left

* Nothing on unrest levels. QA can compare the unrest figure between the games; the level only over several dice.
* What [the big words over a space battle](../battle-words/handoff.md) and the handoffs it names list under "Left" still
  stands.
