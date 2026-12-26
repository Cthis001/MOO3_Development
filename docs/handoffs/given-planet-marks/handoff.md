# Handoff: a planet given to another empire (part of row 7.14), 2026-12-26

Status lives in [`docs/project-plan.md`](../../project-plan.md). Plan and findings:
[`docs/plans/given-planet-marks.md`](../../plans/given-planet-marks.md).

## What this thread did

* A planet given to another empire keeps the turn it was settled and its marks, so it no
  longer shows as Newly Conquered. It still starts at the taker's tax rate. Network
  protocol 53, `PastRules::gifts_count_as_conquests`, kept save `rules-53.moo3save`.

* A planet that breaks away in a revolt notes that turn and has neither mark: New, not
  Newly Conquered. The port did not do that before either.

## For QA

Give a planet away and open it two turns later: its classes are those of any older planet
(size and resources), never New, Newly Conquered or Newly Acquired unless it was so before. One conquered less than
15 turns before the gift stays Newly Conquered, as in the original's code.

## Left

* The planets of a bankrupt empire break away after the step that sets a new owner's tax
  rate (`GameState::deaths` comes after `new_rates`), so they keep the old one. Seen in
  the port's code only, not checked against the original.
