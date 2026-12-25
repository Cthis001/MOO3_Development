# Plan: the notes key after a load, the shade behind a note, and Ctrl+2 to stop auto-run

QA (section 159) and PR 583's leftovers. Client only: no turn rule, protocol or
save change.

1. Read each in the original.
2. A failing test for each, then the fix.
3. Each tried in the running client on the KLACKON turn 200 save and a new game with auto-run.
4. fmt, clippy, the tests with the install and without; notes, plan row, handoff.

## What the original does

* **`m`** goes over the notes of the screen that asked last (manager `+0x18`). The
  galaxy map asks once, as it is set up (`0x450220` at `0x4513be`), and it is set up
  as a game loads and after every turn, before the SitRep opens and asks for itself.
  So with the SitRep opened and closed, `m` shows the SitRep's note. In the port the map
  was not taken to have asked, and asked again as the SitRep closed.
* **Escape with a note up** does nothing (`0x4ee240`). Done with the hot keys.
* **Behind a note** the whole screen, bars too, shows at half its light. The
  layout's whole-screen rect holds `c4white_semi` with 0 at `+0x3c` and 1 at `+0x40`.
  `0x7151c0` passes both on, and `0x747280` draws with them: `+0x40` is how opaque, `+0x3c`
  how bright. So the white, half opaque (alpha 128), is drawn as black. It is the only rect
  in the layouts with a brightness other than 1. This is not the quarter of its light that
  the exit question leaves (`0x7770a0`).
* **Ctrl+2** (`0x4d22e0`, the state that plays a turn, `tGameStateProcessGameTurn`) sets
  `0x9eba3e`. Once the turn is played `0x4d0440` makes the turn that opens the auto-run
  turn: auto-run is off, the type becomes a person's as that turn's orders are carried out
  (order 100), and the person plays it. Outside a turn being played the key does nothing.
  It does not stop the turn at once.

## In the port

* `Hud::galaxy_opens` notes that the map has asked, before the SitRep opens.
* `notes_box` lays a black of alpha 128 over the whole screen first.
* `Session::stop_auto_run` drops the auto-run while a turn is played or between two of
  them. The empire is then the player's from the turn they end, by the system order a game
  saved during auto-run already uses (`SetController`).
* `Session::can_replay` counts that turn as the player's, so its battles are too.
* The original also takes the computer's duties off the task forces (`0x624460`).
  Done after this plan: [`auto-run-stop-duties.md`](auto-run-stop-duties.md).

## Checked in the running client (cthis's PC, 2026-12-25)

* KLACKON turn 200: after the load, with the SitRep closed, `m` shows "The Situation
  Report"; Escape leaves it up; the bars behind measure half (134,148,173 to
  67,74,87), and a quarter behind the question to end the game. The same on Finance.
* A new game with auto-run to turn 40: Ctrl+2 on turn 1 and a plain 2 do nothing;
  Ctrl+2 while it ran stopped it at turn 13. A tax set there held into turn 14, and
  play did not run on.
* Twice more with auto-run to turn 150: stopped at turns 37 and 35, and the next END TURN
  played one turn.
