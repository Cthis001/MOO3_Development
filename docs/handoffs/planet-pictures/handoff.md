# Handoff: planet pictures (rows 7.14 and 9.26), 2026-12-24

Status lives in [`docs/project-plan.md`](../../project-plan.md).

## What this thread did

Plan: [`docs/plans/planet-pictures.md`](../../plans/planet-pictures.md). What
the original does: `docs/reverse-engineering/ui-layouts.md`, "When a planet's
pictures change".

* The pictures a save gives a planet are drawn whatever its climate is now, on
  every screen that draws planets.
* During play they are rolled again by the original's rule
  (`terraform::repaint`), on dice of their own, so no hash or save changes.

## Checked on the real files

* Turn-200 KLACKON save, before main's PR 517 (new light on the balls) was
  merged in: Chi Caneri III is red, Klystron II blue and green, III greyish
  pink with a teal band, IV teal, the same in the Planets list and on the
  system screens.
* Turns 196 to 200, one turn each: 1 of 1,892 planets whose climate stood
  still differs from the original's next save. The original repainted 24, the
  port 20 of those and no others.

## For the next QA

Klystron IV should have been teal before this change too. If it looks dark
green again, give the build and both pictures.

## Left

* The four repaints missed are small terraforming differences: star 51 orbit 1
  (turn 198: the original's climate moved further), star 51 orbit 5 (turns 197
  and 198) and star 129 orbit 2 (turn 197). Perhaps the original drifts back
  and pays to return where the port does not move; not traced.
* Where both repaint, the new pictures differ by chance.
