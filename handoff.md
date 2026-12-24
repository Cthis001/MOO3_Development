# Handoff: small screen gaps of the section 9 QA (row 7.14), 2026-12-24

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoffs before are
`git show 3eb3667:handoff.md` (casus belli after a planet gift, #558) and the
ones it names; their "Left" and "For the next QA" still stand.

## What this thread did

Plan, rules and outcome: [`docs/plans/section-9-small-gaps.md`](docs/plans/section-9-small-gaps.md).

* Ten small differences QA found on the KLACKON turn-200 save are fixed: the
  most people on free planets, the FORCES button's words, the right click on a
  build order (it needs Shift), the planet picked as a system opens, the Planets
  list's place and mark, groups in AVAILABLE ITEMS, Escape on the map, white for
  planets nobody holds, and the order of the next-planet arrows.
* The state hash and the saves are as they were: only screens read the change
  in the sim (`GameState::planet_room`).

## Left

* On the player's own planets, whether the most people also goes by VIEW BY's
  species in a game just loaded. The program allows it; nobody looked.
* A filter that hides the picked planet should drop the pick (`0x4c881b`).
* `.` and `,` with the star system screen alone pick the next planet in the
  original.

## For the next QA

* VIEW BY Geodic on the turn-200 save, then play a turn and look again: by the
  program Alzirr I and II, Alpha Ceti III and Griflet III should now read
  another figure, that of the people who live there. The port does so.
* Shift and a right click on a build order entry: the original should scrap it.
* Open a planet from the Planets list with another PRIMARY picked and press the
  next arrow: it should follow the sorted list.
