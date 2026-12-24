# Handoff: the planet build list, 2026-12-24

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoffs before:
`git show f0f155c:handoff.md` (task forces on expeditions, 9.27, PR 519), `git show 8e7162c:handoff.md` (star system screen, 9.26, PR 520), `git show a49804a:handoff.md`
(drop-down lists, PR 513) and `git show 6422592:handoff.md` (Spies screen, 9.90, PR 512).

## What this thread did

Row 9.24, plan [`docs/plans/planet-build-list.md`](docs/plans/planet-build-list.md), from QA
copy B's round 5 (`VERIFICATION_B-20261224T065400.md`, section 25).

* The build list no longer offers what the planet has. `planet_buildings::takes` is the
  original's filter `0x666020`; the build list, the governor and the local defence share it.
  Turn hashes were the same as before in four games of 50 to 150 turns.
* The list is in the order of the original's technology map.
* The two arrows in the Planets list's Build Queue lines open the planet's military and
  planetary build lists. They do not move queue items in the original.
* A double click on a queue entry does what SCRAP ITEM does.
* Ground units go by the game's own names ("Marine", "Mobile") in lists and queues.

Checked on the turn-200 KLACKON save: Achird I's two lists equal the original's.

## Left

* In the original a double click on an available item builds it, and a right click on a queue
  entry scraps it. The port does neither.
* The empty ground unit descriptions QA saw could not be reproduced; QA should look again.
* The ground battle window still says "Space Marines"; the original's word there was not checked.
* The turn rules sort technologies in a slightly different order from the original's map
  (`research::map_key`, noted in `docs/reverse-engineering/research.md`). Correcting it changes
  how games play out.
* Nine tests in `crates/moo3-sim/tests/original.rs` that read the autosave history (turns 196 to
  198) fail on the PC with and without this change. CI skips them, as it has no game files.
