# Handoff: map stars and fleet move orders (7.14, QA v15), 2026-12-20

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in one place,
[`docs/project-plan.md`](docs/project-plan.md) (row 7.14). The previous
handoff (screenshot audit steps E to H): `git show bed320c:handoff.md`.

## What this thread did

Fixed QA report v15 items 1 and 2 and cthis's note that stars are too big
and ships cannot be moved. Plan:
[`docs/plans/map-stars-and-fleet-moves.md`](docs/plans/map-stars-and-fleet-moves.md).
One PR.

- **Stars shrink with zoom.** `map_star_scale` in `moo3-client/src/main.rs`
  sizes each star picture by the camera zoom against the opening zoom:
  0.55 of the picture there (measured on the original's turn-1 capture
  `MOO3_RE/observed/screens/t0.png`), kept between 0.2 and 1.0.
- **Move orders.** The sim already had the order: `AddWaypoint` (order 64),
  which the AI and the old right-click use, so multiplayer and saves need
  nothing new. Added read-only `moo3_sim::travel::path` (lane path the
  empire knows, as the AI's `settling::route`; else fewest links; else
  straight) and `travel::eta` (turns to the route's end at the task
  force's speed). The client's fleet panel now keeps chosen task forces
  (click one, Ctrl+click for more); a left click on another star sends
  them along the path (Shift+click appends), in the window and in the
  `--click` harness. The line shows "To: Star (turns)" from this turn's
  orders.
- Tests: `a_planned_path_arrives_when_the_eta_says` (sim, fixtures, runs in
  CI) and `sends_picked_task_forces_along_the_lanes` (client, needs the
  install). Screenshots in `C:\Users\c_thi\MOO3_RE\fleetmove` (`a` map,
  `b` panel open, `c` after sending the recon force to Meklon).

## What is next

- The fleet panel's details pane (`system_screen::force_details`) still
  shows the destination from before this turn's orders.
- How the original picks several lines (keys) and its path choice are not
  traced; check on the Linux PC under Wine.
- The rest of row 7.14 as the previous handoff lists it (DIPLOMACY
  exchange panel, ENVIRONMENT panel, SHIP DESIGN tab, and so on).

## Notes for the next thread

- Screenshot with clicks: `moo3-client.exe --mute --no-movies --load
  C:/Users/c_thi/MOO3_RE/longrun/AutoSave_00030.gam --click 677,714 --click
  368,376 --screenshot f.bmp` (1280x800 window: the first click opens the
  recon force's panel, the second sends it to Meklon).
