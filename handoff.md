# Handoff: FLEETS tab ship counts and places, 2026-12-24

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoff before is
`git show a80fba9:handoff.md` (the galaxy map's drawing); its "For the next QA" and
"Left" still stand, as do the older ones it names.

## What this thread did

Plan and outcome: [`docs/plans/fleets-ship-counts.md`](docs/plans/fleets-ship-counts.md).
Rules: `ui-layouts.md`, "FLEETS: system rows, places and cut words".

* System rows leave out orbital ships; a system with only those has no row.
* A travelling task force reads `-> Keoan -> Pinell (3)`; words run to their
  column's edge (`View::column`) and are no longer cut at the cell.
* The diplomacy exchange's MILITARY STRENGTH leaves out Antaran expeditions.
* The Reserves row's colour already matched. Client only: no state hash,
  protocol or save version changed.

## Next: Pinell's Enemy Strength, 37 against 19 (row 8.1, a thread of its own)

Not a counting bug. On KLACKON turn 200 Pinell holds no orbital ships. Playing
the turn from the load, 13 of Trghugu's 15 task forces leave for Drakka and two
stay on defend duty, `42 Carr Armad` and `40 Short Armad` (18 ships each); the
original keeps one (inferred from 19 = 18 + the planet). It agreed at `e0a6f61`
(PR 482). Bisect from there to main, then look at the military AI's defence and
deployment step (`0x62d5d0`, `ai.md` "Defending colonies").

## Left

* FLEETS row spacing (about 34 against 37), and the order of the two
  `10 I.F. Det` rows (the original has Drakka first).
