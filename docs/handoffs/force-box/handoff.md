# Handoff: a force picked in a space battle (row 8.1), 2026-12-28

Status lives in [`docs/project-plan.md`](../../project-plan.md).

## What this thread did

[Plan](../../plans/8.1-force-box.md). Rules: "The panel" in
[`combat-and-columns.md`](../../reverse-engineering/combat-and-columns.md). Client and the recording of a
battle only: no turn rule, order, protocol or save change.

* **Ships in no task force** are "System Defense Ships" on "System Defense", an orbital is "Orbital" on
  "Defend", and the New Orions' guard is "Guardian".
* **A task force's mission** is worded as in CREATE TASK FORCE, "Long Range Attack", not "LongRange".
* **Average Damage and Weapon Range** of a force a person holds stay as they were when the battle began.
  Forces the computer leads, planets, orbitals and forces sent to attack are worked out again every
  20 seconds from the ships they have left.
* **Speed and fighters** are those of the ships a force came with.
* **QA's 1955 against 1267** was most likely closed by PR 730 (guns fire as often as their mount says), later
  than QA's build, which was not run again. One click opening the box was closed by PR 734.

## Left

* With a planet and task forces picked, the original lists the planet first; the port does not.
* The original's 20 seconds have some chance in them; the port's are exact.
* At Tania our fighters were out until 35 seconds in the original (one battle read) and gone by 12 in the
  port, so "Fueling" turns to "In Bay" sooner. That is how the battle goes, not the box; not looked into.

## Traps

* The save before a battle lacks the ships that are built during the turn. At Tania it has nine system
  ships and the battle ten, so figures taken from the save alone come out too low.
* `MOO3_RE/force81/box.py` reads every force's box out of the running original.
