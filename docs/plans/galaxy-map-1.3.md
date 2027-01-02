# Plan: the galaxy map in 1.3 (row 10.40)

cthis chose it for 1.3 on 2026-12-31: [original-bugs.md](../original-bugs.md) rows 199, 202, 203 and 204, and "A new task force is not on
the star map". A game of the original's keeps all five.

## What changes in a game of 1.3

1. **Where the map stops** (199, 203). The middle goes as far as the outermost star on every side: the box is no longer mirrored, nor cut
   to whole parsecs. Inside it a star always shows between the menu bar and the tabs: where none would, the map goes back to the nearest
   place where one does. That holds after a drag, the edges and the arrow keys, and after zooming, turning, tilting and a new window size.
   Sliding along stays possible, so a gap is gone round. One wider than the view (133 parsecs at the closest zoom) is crossed by zooming out.
2. **A star is in the very middle** once the map goes to it (202): a game's opening, `h`, `s`, LOCATION.
3. **A drag** (204) counts every pixel, across and down alike, however slow or fast, and the last bit before the button is let go. The
   speed stays the one of `MapScrollingSpeed` (2.35 times the pointer at 50 and the closest zoom): bug 204 is the lost steps, not the speed.
4. **A new task force** has its picture on the map, its line in an open fleet panel (not picked, so that what the player picked stays) and
   its stop of the `f` key at once, and can be sent the same turn.

## Only the client: no protocol number

Nothing here touches a rule, order, message, save or hash. In the original's version the `b` key already lists a new task force, which can
then be sent the same turn: the orders are the same ones. In them a task force number from the turn's starting count up stands for the
player's own first, second, ... new one, and every machine puts in the real one as it plays the turn (`GameState::carry_out`, PR 569), so
two players who both form and send a force do not get each other's. All ask `GameState::edition`, never the player's setting.

## Steps

1. Tests in both versions: the camera's stops, its middle and its drag; the map's list; two players' new forces sent the same turn have a test already
   (`a_new_task_force_is_there_at_once_and_sent_the_same_turn`).
2. `camera.rs`, then `main.rs` (`App::keep_map`, `App::drag_on`, `Hud::list_new_fleets`).
3. Format, Clippy, all tests. The map's pictures need the original's files, which the cloud does not have: looking at them is left to QA.
4. Plan row, bug rows, ui-layouts.md, handoff.
