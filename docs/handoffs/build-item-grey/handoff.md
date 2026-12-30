# Handoff: BUILD ITEM on a planet's build list (row 7.14), 2026-12-30

## What this thread did

[Plan and outcome](../../plans/build-item-grey.md). No fault: BUILD ITEM is grey while the planet's queue holds three
entries, in the original too. QA had looked at Rosa II (three queued) in the port and at Rosa IV (none queued) in the original.
Clicked through on both planets, the two games do the same. No code of the game changed, only a test:
`build_item_waits_for_room_in_the_queue`.

## Left

* What [five battles of the long game](../long-game-battles/handoff.md) lists under "Left" stands, but for the military grants, which are settled.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).
* Small differences of drawing seen beside the original on that list, none looked into:
  * the lines under an opened ship (x 1, x 5, x 10) start 8 pixels too far right, the other lines 2;
  * a design whose name begins with an odd character (QA's "QAFrig1" of `gs27o.gam`) shows a crossed box there, the original a gap;
  * Troop Ship's small picture in CURRENT BUILD ORDER at Rosa II is another ship's than in the original.

## Traps

* Before calling a grey button a fault, look at what is queued and whether both pictures show the same planet: GDP Local and
  INCOME SOURCES tell planets apart.
* A viceroy (Planet Econ AI) keeps a homeworld's queue full, so there SCRAP ITEM comes first, in both games.
