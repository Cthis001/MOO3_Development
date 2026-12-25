# Handoff: a new task force the turn it is made (controls audit 1), 2026-12-25

Status lives in [`docs/project-plan.md`](../../project-plan.md), row 8.7.

## What this thread did

Plan: [`docs/plans/new-task-force-same-turn.md`](../../plans/new-task-force-same-turn.md).
PR 569.

* Screens and clicks read `Session::view()`: the game with the waiting orders
  that form forces carried out (`GameState::with_orders_shown`). The game
  itself, saves and the network change only at END TURN, by the orders, as before.
* In an empire's orders a task force number from the count the turn starts with
  stands for its own first, second, ... new one. The turn swaps in the real
  number (`GameState::carry_out`, `Made`).
* `Session::withdraw` of an order that formed a task force takes back that one's
  orders and renumbers the later ones. `Session::made_as` and
  `Hud::follow_new_forces` keep what is picked on the same force after the turn.
* `PROTOCOL` went up, with a kept save.

## For whoever adds to it

* **A new `Command` with a task force in it** goes into `Command::task_force_mut`,
  and one that forms a task force into `Command::forms_task_force`. Without that
  it reaches the wrong task force, or shifts the numbers of the ones after it.
* **An order whose effect should show at once**: carry it out in
  `with_orders_shown`, in the order the player gave it, and name it in
  `Command::shows_at_once`. Then no screen may fold the same order in from
  `queued` again.
* `BattleOrder` keeps real numbers: it is given after the turn is played.

## Checked in the running client

Windows, the real install, KLACKON turn 200 and a turn-60 game: one force and two
in one turn, colony ships settling, troops, two expeditions, a save after END
TURN, and two clients in a network game with no desync over 3 turns.

## After QA (2026-12-25)

QA found that the original's star map does not show a new task force before END
TURN. Its map keeps a list of ship pictures that is made again only at a new
turn, a load, and the `b` key (read in the code, not watched). The port's map
does the same now: `Hud::map_lists`, set by `Hud::list_fleets`. A new force is
in SHIPYARDS, the star pop-up and MY FORCES at once, and can settle a planet of
its own star; it can be sent elsewhere after `b` or END TURN. A new way to give
orders on the map must leave out numbers from `map_lists` up.

"The row does not pick" was no fault: the panel opens with every line picked,
so a click on the only one takes the pick off, as in the original.

Left for QA: in the original, ACCEPT, close the screen, press `b`: the ship
picture should appear, and the force can be sent. The original also sends a
task force whose ship picture is dragged onto a star (`0x49de40`, from
`0x568777`; read, not watched). The port has no such drag.

Tried in the running client on the KLACKON turn-200 save: hidden the turn it is
made, sent to Tania after END TURN, on the map after a load, a colony ship
settling at its own star. The keys `b` and `f` are covered by a test only.

## Left

* Saves made before END TURN keep the waiting orders since PR 576.
* `moo3-headless --load` refuses a KLACKON turn-203 save the client loads ("turn 1
  came out ..."). Not tried on the build before.
