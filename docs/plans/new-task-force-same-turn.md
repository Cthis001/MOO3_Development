# A new task force the turn it is made (controls audit, fault 1)

Goal: a task force accepted on SHIP TASK FORCE is on the star map, in the
system's FORCES list and in the FLEETS tab at once, and takes orders that turn,
as in the original (ACCEPT `0x4dd6f0` makes it through `0x5a27d0`). The same for
a ground force put aboard it or on a planet.

## How

The game itself still changes only at END TURN, by the orders, so every
machine of a network game and every replay goes on doing the same.

1. **The number of a force not made yet.** Orders name a task force by its
   number, and the turn hands numbers out in the order the empires' orders are
   played, so a player cannot know the number the turn will give. In a player's
   orders a number from the count the turn starts with stands for the player's
   own: the first is the first task force their orders form this turn, and so
   on. A refused order to form one keeps its number, so those after it still
   mean what they meant. The turn swaps in the real one (`GameState::carry_out`).
   Orders in battles (`BattleOrder`) are given after the turn is
   played and keep the real number.
2. **What the player sees.** `Session::view()` is the game with the waiting
   orders that form forces already carried out, by the turn's own rules.
   Screens and clicks read it; END TURN, saving and the network do not.
3. **Taking an order back** (`Session::withdraw`) that formed a task force takes
   back the orders given to it and renumbers the later ones.
4. **Selections** by number are dropped or found again after the turn.
5. `PROTOCOL` goes up: an older build refuses such an order. No order an
   older build could give plays differently, so its saves need no `PastRules`.

## The map (corrected 2026-12-25)

QA compared this with the original. There a new task force is in SHIPYARDS and
in the star's lists at once, but on the star map only from END TURN or a press
of `b` (and a star's panel that was up as the force was formed keeps its
"Ships" until it is opened again), so it cannot be sent before that (`0x566fd0`; write-up in
[`ui-layouts.md`](../reverse-engineering/ui-layouts.md)). The goal above was
wrong there. The port's map now does the same: `Hud::list_fleets` on a new
turn, a new or loaded game and `b`; the ship pictures and the `f` key leave out
those made since (as did the right click that sent forces, gone since PR 589).

The fleet panel was right: it opens with all the player's lines picked, and a
click on the only picked line takes the pick off (`0x7006c0`), in both games.

## Checks

* Sim: a force formed and sent in one turn moves that turn, with computer
  empires and a second player before it in the order; a refused forming order
  does not shift the later numbers; a save of such a turn loads.
* Client: form, see, send, END TURN, in the running client.
