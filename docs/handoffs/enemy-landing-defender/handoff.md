# Handoff: what a defender sees when an enemy lands (row 8.2), 2026-12-29

## What this thread did

QA's two questions about the ground combat window of a player who is invaded, settled in the original's code and in its own
defender's window. **No turn rule changed**, so no new protocol.

* **"ATTACKER: Khanvonno" is right.** That panel names the attacker whoever looks. The list of plans is the defender's own.
* **Militia "0/7" is right for a moment.** Both figures fall while the report plays. At its end they read 0/0.
* **The battle plan box opens two lines below the plan the dice drew**, for attacker and defender, and READY orders that one:
  the original's own mistake (bug 218), now in the port too, with the intensity it lights.
* **The DETAILS tab** is now as the original's: "58 Mobile Army", "1 Mobile", militia under "Unknown", black letters, closer lines.
  Only the arrow folds a heading. The mouse wheel scrolls the open tab's list.
* **`--battle-planet "Sol III"` or `--battle-planet capital`** with `--battle invaded` picks where the enemy lands.

## For QA

* `moo3-client --load SAVE --battle invaded --battle-planet capital` on a save with several colonies: lose the capital. Does the game
  go on, what do the SitRep and the Planets list say, and where is the new capital?
* The same with a planet's name, and with a wrong name (it says so and stops).
* In the ground combat window as defender: ATTACKER is the enemy, OUR FORCES are yours, the plans start with "Defender". Let the
  report play to its end: beaten kinds of unit read 0/0.
* DETAILS beside the original's: a landing of your own on one save in both games. The units' numbers differ (see Left).
* The battle plan it opens on, against the original on the same save: the plan drawn is dice, so another plan is no fault.

## Left

* The original numbers every unit an empire builds ("434 Mobile"); the port does not keep that number and counts the side's units.
* The defender's battle report and result were not seen in the original, only read in its code.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* To see the original as another player: set the byte at `[0x9d8d94] + 2` of a private copy's memory just before the window opens
  (`MOO3_RE/land82`: `orig.py`, `poke.py`, `d1.py`, `d2.py`). READY then does nothing, as the game does not wait for that player.
* The port draws a frame after a click: wait before a picture, or it shows the state before.
