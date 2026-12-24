# Handoff: five small drawing gaps (row 7.14), 2026-12-24

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoffs before are
`git show e615479:handoff.md` (the Exchange Items lists) and the ones it names; their
"Not done", "Next" and "Left" still stand.

## What this thread did

Plan: [`docs/plans/fine-graphics.md`](docs/plans/fine-graphics.md); write-ups:
`ui-layouts.md`, "The lists' planet pictures" and "Slider bars", and
`3d-models.md`, "The orbital bases".

* Finance BUDGET: the slider amounts and TOTAL SPENT have commas.
* Buttons whose kind has bit 4 or 8 keep their corners and stretch only their
  middle. That mends the top bar's treasury piece and the SHIP DESIGN tabs,
  and touches buttons on nearly every screen.
* The Planets list and the star system screen wrap and light their planets as
  the original does (`planet_ball.rs`), with the names and turns main reads from
  the save.
* SHIP DESIGN shows an orbital base's own model, a textured mesh (`.QSM`).
* The Technology sliders' green came with main meanwhile; that one is kept.
* The treasury's digits were already the original's size.

## Left

* In a large window a big planet on the star system screen has a slightly
  stepped edge: `planet_ball::draw` makes it at its map's 90 pixels and the
  window enlarges it. Drawing it at its final size would mend that.
* Orbital bases show in SHIP DESIGN only: battles (row 9.14) still lack them.
  What the mesh's drawing flag `0x44` (`0x778d10`) does is not known.
* Four small button pictures are drawn over their rect where the original
  keeps their own size (`ui-layouts.md`, "Not done").

## For the next QA

* No picture of the original with an orbital base in SHIP DESIGN was on the
  Windows PC: compare its size, tilt, light and turning (Battle Cruiser,
  Orbital Star Base).
* Compare a system screen's planets and moons, and the round-ended buttons of
  Personnel and the Foreign Office, with the original.
