# Handoff: the speed of AUTO-BUILD's colony ships (part of row 8.7), 2026-12-28

Status lives in [`docs/project-plan.md`](../../project-plan.md). What the root
[`handoff.md`](../../../handoff.md) and the handoffs it names list under "Left" still stands.

## What this thread did

[Plan](../../plans/auto-build-speed.md). QA's Trilarian turn 41 save: AUTO-BUILD's colony star ship was on a larger
hull than the original's, took less capacity and went 180 Gm/s, not 1080. No turn rule, order, protocol or save change.

* **The larger hull is cthis's choice** (bug 185: the smallest hull that fits) and stays.
* **The figures were right.** For the same hull, parts and engine speed the port gives every figure QA read.
* **The slow engine is gone.** A design moved up a size had its engine at a tenth of its best speed. It now runs as
  fast as the room left allows, up to the 60 percent the original asks for (`designer::quicken`): 1021 Gm/s for that
  colony ship at 284/284, same hull and cost.
* The computers' designs come from `auto_design` and `smallest_design`, which are as they were.

## Left

* Nothing here. The Planets screen's picked planet, from the same QA report, is another thread's.

## Traps

* The size box keeps the hull AUTO-BUILD moved up to, so the next mission is designed for that size. QA's Light Cruiser
  system ship came from the colony ship before it.
