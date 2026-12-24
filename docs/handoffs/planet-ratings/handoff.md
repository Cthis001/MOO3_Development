# Handoff: planet fertility and mineral ratings (row 7.14), 2026-12-24

Status lives in [`docs/project-plan.md`](../../project-plan.md).

## What this thread did

Plan and outcome: [`docs/plans/planet-ratings.md`](../../plans/planet-ratings.md).

* Fertility words and the Fertility sort count each region for the people who
  live in it; VIEW BY's species counts for empty regions only.
* The Planets list's minerals word averages the regions' levels. Every other
  screen, and the Minerals sort, keeps the planet's plain rating.
* Two specials stand in the original's order: the regions', then the planet's.
* The research estimate takes planets in the order they were gained.

## For the next QA

* On the turn-200 save, look at the planets under Kinokovi and at Size, then
  Fertility, by Humanoid. The test on the save passes; the game window was not
  opened.
* SURVEY and the planet screen can now show another fertility on planets where
  several peoples live.
* Planet pictures "differ per row": name one planet and give both shots.

## What is next

* Research expected next turn is 7,919 against 7,931 (7,902 before). Read the
  additional research amount on the original's Finance screen on this save:
  3,966 confirms the lead in the plan, 3,942 rules it out.
* The port's figure falls by about 9 after a click on a research share; the
  original's stays. Not traced.
