# Handoff: allies side by side in a battle (row 8.1), 2026-12-30

## What this thread did

[Plan and outcome](../../plans/8.1-allied-battle.md); write-up "Allies on one side" in
[combat-and-columns.md](../../reverse-engineering/combat-and-columns.md). Network protocol 114 (113 is another thread's).

* The original's battle screen knows sides, not empires. An ally's ships, planets and moons are green, are picked with one's own, and take
  the player's orders; General Retreat and the opening camera go by the side too. The port does the same now, for host, guest and with a
  computer ally, whose ships held their place before with nobody able to tell them anything.
* In the original only one of two allied people on Control leads, and the other's clicks do nothing (bug 222). In the port both lead all
  the side's ships and the later order counts.
* Someone who only watches while the ally has Control calls off their own ships alone with General Retreat.

## For QA

* The two-player allied battle again, both on Control: the ally's task forces are green in both windows, either player can move or
  retreat either's ships, and both see it happen.
* In the original with a computer ally at your side (Control Combat): the ally's ships should be green and follow your orders. This was
  read from the program's code, not watched.

## Left

* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* Who may order a piece is decided twice: the client picks by side (`View::ours`, `whose`), and the turn checks again (`counts` in
  `moo3_sim::battle`). Change both.
* A side's `held` comes from anyone on it with Control, so whatever may order must cover all the side's ships, or some stand still for good.
