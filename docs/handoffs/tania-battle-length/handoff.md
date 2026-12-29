# Handoff: how long the battle at Tania lasts (part of row 8.1), 2026-12-28

Status lives in [`docs/project-plan.md`](../../project-plan.md).

## What this thread did

[Plan and figures](../../plans/8.1-tania-battle-length.md). Network protocol 85 (83 was never used).

* **The port's battle does not end too soon.** Most of the length is the side the enemy starts on, and by side both games lost
  the fleet at the same time. GENERAL RETREAT makes no difference in either.
* **The planet fell too late, now mended.** Enemy fighters beside our fleet now and then break off to the planet. That comes from a fault in the
  original's way finding, which the port now copies, and from going round where the ships are, a second behind their task
  force. The planet goes before the fleet about as often as recorded (9 of 35, original 8, before 1.4).
* Battles nobody watches are untouched. Turns played before keep the old way (`PastRules::ways_without_leftovers`).

## Left

* **Our fleet now lasts 3 to 6 seconds longer than recorded** when the enemy starts at +x+y, +x-y or -x+y. Few recordings (4 to 6 a side), but
  a little more than chance gives. Something else keeps it alive too long.
* **Our fleet stops on its way** in the original too (3 of 13 early recordings), but more often in the port (106 of 160). Not explained.
* Task forces' own ways still go round each other's own places, not the ships'. The original uses the ships' there too.

## Traps

* Compare battles by the side the enemy starts on, never all together; `MOO3_RE/watch90/cmp.py` does it from recordings and port runs.
* The recorder (`watch90/rec_t.py`) pauses about every 4 seconds, for up to 1.5. Count orders between the gaps, not lists.
