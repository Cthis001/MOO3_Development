# Handoff: the Econ AI's tax change shows the same turn (row 9.8), 2026-12-24

Status lives in [`docs/project-plan.md`](../../project-plan.md).

## What this thread did

Plan, cause and measurements: [`docs/plans/econ-ai-same-turn.md`](../../plans/econ-ai-same-turn.md).

* The original runs a person's own AI player as their turn opens, after the
  autosave. The port ran a person's viceroys inside the next turn, so the same
  tax change showed a turn late. They now run in `GameState::open_turn`
  (`homeworld::run_viceroys`); computers' still run in the economy turn.
* The network protocol is 22: every PC in a game needs the same build. Port
  saves from older builds of games with a person's planets stop as "another
  build or other rules", as after any rule change.

## For the next QA

* KLACKON, Planets list, DETAILS Economic, Achird II to IV: open the
  original's `AutoSave_00202.gam` in the port (17%), or play one turn from
  `AutoSave_00201.gam`. Turn 203 is 18% again.
* Compare rates with the original's screens, not with its autosaves: a save
  holds the rate from before the viceroy.

## Left

* Whether the original's top-bar money and bankruptcy warning already count the
  new rate as the turn opens was not traced.
