# Handoff: the SHIP TASK FORCE screen in 1.3 (row 10.41, part 1), 2027-01-02

## What this thread did

[Plan](../../plans/task-force-screen-1.3.md). The client only: no protocol number, no `PastRules` entry, no new kept save. A game of the
original's keeps all of it as it was. Bugs 111 to 114 and 119, all in `task_force_window.rs`, which asks `corrected`:

* **A failed AUTO-BUILD** shows the empty rings and, in place of the rules, why it failed.
* **CLEAR ALL SHIPS** shows the rules for empty rings, and the army stays in sight.
* **Another mission for an army** makes a task force of that mission and leaves the army behind (`Window::aboard`).
* **A dragged ship** goes to the slot it is dropped on, and the rules follow (`Window::change_ring`).
* **Ships of one speed** keep the empire's order (`sort_pool`).

Bug 165, how much of a task force is left, needs a new figure in the game's state. It is the second part of row 10.41, with protocol 177, and
has its own pull request.

## Choices made

* An army can only go aboard a Transport, so with any other mission it stays in the pool, to be formed again. Its picture goes while it is left out.
* A ship can be moved within its ring too. So a ring can have one design in two slots, each with its own number.
* A ship taken out of the rings goes back to its place in the list. In the original it goes to the end.
* After a failed AUTO-BUILD the reason stays until the next change, which shows the rules again.
* The buttons for adding and removing go grey in 1.3 when no ship is lit or the picked one has left the rings.

## Checked

Six tests with a made-up game, in both versions. The screen itself was not seen: that needs the original's files.

## QA, in a new 1.3 game and the same in an Original game

Open SHIPYARDS, DEPLOY TASK FORCE with some ships in the reserve (or load a late save of each version).

1. Size Detachment, Mission Reconnaissance, AUTO-BUILD: a scout is in a ring. Now Size Armada, AUTO-BUILD: 1.3 empties the rings, total 0, one
   red line says "insufficient ... ships to build taskforce", ACCEPT and CLEAR ALL SHIPS are grey. Original still shows the scout.
   Size Detachment again: 1.3 shows the usual rules.
2. AUTO-BUILD one that works, then CLEAR ALL SHIPS: 1.3 shows the rules in red. Original shows them black.
3. Form an army (GROUND FORCES, then aboard ships). CLEAR ALL SHIPS: 1.3 still shows the army's picture. Original hides it.
4. The same, and pick Long Range Attack: 1.3 changes the name to "... Long ...", drops "transport capacity needed" and hides the army. Pick
   Transport: all back. Pick Long Range Attack, AUTO-BUILD, ACCEPT: a Long Range task force, and the army's units still in the pool. Original
   changes only the words, and makes a transport.
5. Put warships of two designs in the core. Drag one to the last slot of the escort ring: in 1.3 it lands there; Original, the first empty
   one. Drag a second of the same design onto it: 1.3 shows 2 on that slot. Original puts it in another slot.
   The rules change at once in 1.3.
6. Note the order of the list. AUTO-BUILD and CLEAR ALL SHIPS several times: 1.3 always lists the same order. Take one ship out of the
   rings: it is back where it was. In Original equal ships may change places.
7. Two players over a network in 1.3: one makes a task force by dragging, END TURN for both: no desync.

## Left, as leads

* Part 2 of the row: how much of a task force is left (bug 165), [done since](../task-force-strength-1.3/handoff.md).
* The FLEETS tab's list still shuffles lines that are equal in all it sorts by, in both versions. No bug row chose that for 1.3.

## Traps

* The older tests of this screen skip without `MOO3_INSTALL_DIR`. `made_up` in its tests builds a game that needs no install.
