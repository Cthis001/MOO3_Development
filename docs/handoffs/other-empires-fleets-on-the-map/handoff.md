# Handoff: other empires' fleets on the star map (row 7.14), 2026-12-29

Status lives in [`docs/project-plan.md`](../../project-plan.md).

## What this thread did

[Plan and figures](../../plans/7.14-fleets-on-the-map.md); the rule is in
[`ai.md`](../../reverse-engineering/ai.md), "What an empire sees". Network protocol 88.

* **The map drew other empires' fleets too soon.** The original sees along a lane only with both its ends explored; the port
  wanted one. It also marks the fleets at the star its scan goes on from, not the one it gets to (original bug 209, kept),
  and works all this out once, as the turn ends.
* It happened on loaded saves and in the port's own turns. Only the map and the computers' defence planning go by this scan.
* `Fleets::seen` keeps who sees each task force, read from the original's saves too. Older games keep the older rule
  (`PastRules::sees_unexplored_lanes`).
* In 74 of the original's saves 45,453 of 45,469 answers agree.

## Left

* Nothing known on this. QA can load turns 28, 50 and 59 again, and look at the map after a turn of its own.
* The ordered list of what comes next is still section 5 of [the plan](../../project-plan.md).

## Traps

* A test that moves a foreign task force by hand must empty `fleets.seen`, or the scan of the last turn's end still counts.
* A fleet that shows on the map in neither game may still be on its way: the original's own FLEETS and FORCES do not go by
  the scan, so do not take them as proof of what the map should show.
* `task_force_sight` (ignored test) sets the port against the bits in any folder of saves in seconds once built.
