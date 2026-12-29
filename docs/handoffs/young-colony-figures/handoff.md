# Handoff: a young colony's expenses and most people (row 7.14), 2026-12-28

Status lives in [`docs/project-plan.md`](../../project-plan.md). What the root
[`handoff.md`](../../../handoff.md) and the handoffs it names list under "Left" still stands.

## What this thread did

[Plan and numbers](../../plans/young-colony-figures.md), on the original's turn 6 save with the colony Tiam II.

* **EXPENSES 136 against 130 AU is chance.** The viceroy may put a ship in the military queue as a loaded turn opens, in both
  games. With such dice the port shows the original's 136 and 117, and 201, 189 and 192 a turn later.
* **Most people 76 against 80 was a rule the port had left out.** The growth spill asks every region how full it is first, so
  an empty one remembers what it holds for no species until the next turn starts, also when growth moves in. The port did so
  for migration's settlers only ([population.md](../../reverse-engineering/population.md), "What an empty region remembers").
* **Network protocol 82**; 83 is the next free number. Earlier saves go by `PastRules::spills_forget`.

## Left

* For QA: the cap is 76 only after a turn that moved Tiam II's growth to a second region (35 dice of 240 in the port), and
  back at 80 a turn later. A single comparison can read 80 in one game and 76 in the other, whichever way round.
* The original was not run for this: the rule is read from its code and fits QA's one picture.

## Traps

* A figure one below or above after a turn can be `Region::remembered`: print it with each region's people first.
* The probe and the save are in `MOO3_RE/tiam` (`tiam_probe.rs`, an example of `moo3-sim`).
