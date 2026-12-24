# Handoff: the planet's funding sliders change its figures (row 9.24), 2026-12-24

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoffs before are
`git show 7297120:handoff.md` (GROUND FORCES' recruits and lists, #557) and the
ones it names; their "Left" and "For the next QA" still stand.

## What this thread did

Plan, trace and figures:
[`docs/plans/planet-spending-slider.md`](docs/plans/planet-spending-slider.md);
the original's rules are in `ui-layouts.md`, "The funding sliders".

* Moving a slider changes Production, Pollution, Expenses, Ending Bank and
  Production Points at once, as in the original. A tax rate, the gift box and
  build orders count in them too (`main_screen::ordered_planet`).
* The sliders hold AU (`planet_screen/funds.rs`): the drag, the words, the
  arrows (1% or 1 AU) and a press beside the thumb follow the original.

## Left

* Production Points of Achird I on turn 201: 3778, original 3777.
* The sliders lowered by another's rise are ordered as the person's own; the
  original marks them as not.
* A new tax rate's income shows at once; the original shows it when the screen
  is opened again.

## For the next QA

* Hold a slider's arrow and its bar in the window: they repeat after 1 s and
  0.5 s, then every 0.1 s. Only the rules are tested, not the window.
* Raise a slider past what is left over: the others go down an AU each in turn.
