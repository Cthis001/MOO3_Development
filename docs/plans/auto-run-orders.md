# Plan: orders of the turn auto-run starts in

With auto-run on, a player gives orders on turn 1, ends the turn, and the
computer plays from there. The whole order set of turn 1 was refused
(`IssuerIsAi`).

1. Show the fault in tests: several orders on turn 1 with auto-run on, the turns
   between, and the turn the player is back.
2. Read in the original what a player's order does while the local player's type
   is the computer's, who plays the turn before the auto-run turn, and what a save
   made during auto-run opens as.
3. Fix it without touching how a player who drops out of a network game, or comes
   back, is handed over: that is right (`0x4c6ac0`).
4. Old saves keep loading by the rule they were played by. Raise `PROTOCOL`, write
   the kept save.
5. On cthis's PC: the running client, a copy of a player's save with an auto-run in
   it, a save made before END TURN on the turn auto-run starts.
6. Notes, handoff, merge on green (Windows and Linux).

## Cause

#537 made a system `SetController` order count before anyone's orders, as the
original does for a player who leaves a network game. Auto-run used the same
order and counted on it taking effect from the next turn. So since then:

* **On:** the computer played turn 1, and the player's orders were refused.
* **Off:** the empire was a person's before the orders of the turn before the
  auto-run turn, so neither the computer nor the player gave it any that turn.
* **A save made during auto-run** opened with the empire still the computer's and
  no auto-run on, so the player's orders were dropped every turn from then on.

## What was done

* A new system order, `Command::HandOver`: the empire changes hands as the turn
  ends, before the next one opens. Whoever has it plays the turn, and a person's
  advisers open the next. Auto-run uses it both ways.
* When the computer has the player's empire and no auto-run is on, the empire is
  the player's from the turn they end (`SetController`, as for a player who comes
  back to a network game).
* `PROTOCOL` is 32, as an older build refuses the new order. `PastRules` needs no
  entry: `SetController` still does what it did, so older saves with an auto-run
  play again as they were.

## The original (read from the code)

See "Auto-run's turns" in [`ui-layouts.md`](../reverse-engineering/ui-layouts.md).
Turn 1's orders count there, on top of the computer's; the computer plays every
turn between; a save loads with the person in control. On the way back the
computer's task forces lose their duties, which the port did not do and now does.
Left different on purpose: the port's computer gives no orders on turn 1 and on the
auto-run turn, where the person's advisers do.

## Checked in the running client (cthis's PC, 2026-12-25)

* Auto-run to turn 6: all 19 orders of turn 1 in two games counted (budget, tax,
  oppression, design and its build, queue, spending, a scout, research); main
  refused them all. Turns 2 to 5 ran, play stopped at 6, and its orders counted.
* An autosave of turn 3 opened, stayed, and took orders. A save made on turn 1
  before END TURN kept its 10 orders and carried them out.
* A copy of the player's turn 52 save loads and plays on, as do its autosaves.
