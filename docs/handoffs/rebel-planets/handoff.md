# Handoff: rebel planets follow their own people (row 9.102), 2026-12-25

Status lives in [`docs/project-plan.md`](../../project-plan.md). Plan and outcome:
[`docs/plans/rebel-planets.md`](../../plans/rebel-planets.md). What the original
does: [`breakaway.md`](../../reverse-engineering/breakaway.md).

## What this thread did

* Two empires that start with one race are now two peoples, as in the original.
  A planet that breaks away joins a nearby empire only when that empire is of
  the planet's own people: the empire they came from, or one that broke away
  from it. Otherwise it founds an empire.
* It goes by the people who live there, not by its owner. A conquered planet can
  go back to the empire it was taken from.
* The same mistake was in four more places, all put right: people on a planet that
  changes hands (they took the new owner's name when both were of one race),
  migrants, the worth of a technology between two empires, and the outrage when an empire's
  last capital falls.
* `PROTOCOL` is 45. The rule before is `PastRules::peoples_by_race`, and
  `rules-45.moo3save` is the new kept save.

## What QA should look at

Start a game where two computers have one race (or yourself and one computer).

* Take a planet from the empire of your own race. Its people should stay apart
  from yours, with unrest and output of their own, and not become yours.
* Let such a planet revolt until it breaks away, with that empire next door: it
  should go back to them. With only another empire of the same race near, it should
  found an empire of its own.
* Load a save from an earlier build and play a few turns: nothing on the screens should
  jump on the first turn.

## Left

* Screens name people by race, so two peoples of one race read the same.
  Whether the original tells them apart anywhere was not checked.
* The rule for who takes a rebel planet rests on the original's code alone: no save of
  the original was searched for one that shows it.
* `git status` can hide a new `rules-N.moo3save`: add it with `git add -f`.
