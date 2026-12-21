# Plan: map stars that shrink, and fleet move orders (7.14, QA v15)

From QA report v15 items 1 and 2 and cthis's note of 2026-12-20: "stars
are still to large, and zooming out the stars reduce in size in the
original", and ships "can't receive orders to move. normally done by
selecting specific task force or multiple task forces from popup and then
selecting a star."

## What is there already

- The sim moves task forces along their route (`moo3_sim::travel`,
  `advance` and `move_fleets`, run at the end of the turn). The route is set
  with `Command::AddWaypoint` (order 64: `None` clears it, a star is added
  to its end). The AI and the old right-click send use it, so the order goes
  through the multiplayer turn exchange and replays from saves already. No
  new command is needed (a new one would change the save and net format for
  nothing).
- The sim finds lane paths for the AI (`settling::route`, fewest known
  links), but nothing public.
- The map draws star pictures at the window scale only
  (`main.rs`, `map_stars`), so zooming leaves them the same size.

## Steps (one PR)

1. Stars: size each star picture by the camera's zoom against the opening
   zoom (6 pixels a parsec of the 800x600 screen), times 0.55 (measured on
   the original's turn-1 capture `MOO3_RE/observed/screens/t0.png`: its
   flares are about 17 pixels where the port drew 33), kept between 0.2 and
   1.0 of the picture so they end as small dots and never blow up into
   pixels.
2. Sim: `moo3_sim::travel::path` (the lane path the empire knows, as the
   AI's) and `travel::eta` (turns to the end of a route at the task force's
   speed, stops at other empires' stars ignored). Read-only helpers, so
   determinism is untouched.
3. Client: the fleet panel keeps a set of picked task forces. A click on a
   line picks only it; Ctrl+click adds or drops it. With the player's own
   forces picked, a left click on another star sends them there along the
   lane path (clear, then one waypoint per star); Shift+click adds the path
   to the end of their routes. The panel stays open and shows the new
   destination and the turns to get there. Both the window and the
   `--click` screenshot harness use the same code.
4. Tests (sim helpers, client orders), plan row 7.14, RE note,
   handoff.md, PR.
