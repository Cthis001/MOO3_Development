# Handoff: fleet routes and the star map's fleet box (rows 9.63 and 7.14), 2026-12-24

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoffs before are
`git show 9a09f03:handoff.md` (build queues after loading, #564) and the ones it
names; their "Left" and "For the next QA" still stand.

## What this thread did

Plan and outcome: [`docs/plans/fleet-routes-and-box.md`](docs/plans/fleet-routes-and-box.md).
Rules: `ai.md`, "Routes keep to the lanes"; `ui-layouts.md`, "Ship pictures and
the fleet panel".

* **Route.** Drakka to Tegmine on the KLACKON turn-200 save goes by Keoan,
  Tania and Achird, as in the original. An empire may pass a star where its
  system still lists a region, and the original never takes people settled over
  off that list. Read from saves and kept in play (`system::OldClaim`);
  [`original-bugs.md`](docs/original-bugs.md), 167. Computer empires' routes
  follow the same rule.
* **Second try.** With no way by known lanes a person's way may leave them, as
  the original prices it (`travel::way_any`).
* **Fleet box.** Place, lines, colours, picking, details, buttons and scroll
  bars as traced. Task forces under AI orders show no way and take no click
  until CLEAR AI ORDERS, which also drops an order to settle a planet.

## Left

* The box cannot be dragged, and its list scrolls by lines, not pixels.
* A computer's way may begin at a star it may not pass, and leaves out unknown
  lanes where the original charges the off-road price.
* Pointing at the star the picked task forces are at: the original would by its
  code write "ETA: 0 turn(s)" there (read, not seen); the port writes nothing.

## For the next QA

* KLACKON turn 200, Drakka: open the box, pick 14 Short Flot, CLEAR AI ORDERS,
  point at Tegmine and at Jobe, and compare with the original (9 and 7 turns).
* In the original, click a star while a picked task force still has AI orders:
  the program says nothing happens and the box stays.
* In the original, send a task force, then point at another star without picking
  again: the program says no way shows.
* A box with five or more task forces, scrolled, and another empire's box.
