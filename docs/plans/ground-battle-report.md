# The ground battle's screen and report as the original has them (row 8.2)

QA compared GROUND COMBAT: PHASE 2 in both games on 2026-12-26, from the same
save (KLACKON turn 202, the landing at Pinell).

## What the original does (read from the program)

* **Battle intensity** (`0x442d60`, `0x440690`). Low is lit when the window
  opens. Picking a plan that sets the intensity lights that one; a plan that
  leaves it open changes nothing.
* **OVERVIEW** (`0x441480`, names from the end of `0x596a40`). Seven lines:
  Infantry, Marine, Mobile, Armor, Battleoids, Militia and Support, which
  counts every other type. The sixth is cut by the list's foot.
* **After the battle** (`0x43ff70`, `0x5978a0`) the list holds the theater,
  terrain, battlefield and initiative, then each radio line as it is heard,
  then ten lines of the side's own account. It goes to its end with each.
* **The map** (`0x43fda0`): each side's colour shows only through the
  picture's lines, the rest is black.
* The unit's details are emptied, and the panels' titles sit lower.

## Steps

1. `GroundRecord` keeps the region, its terrain, the battleground, who went
   first, the special weapons and what is left of each type.
2. The window: the light, the seven lines cut by pixels, the list of rows
   with its bar and the wheel, the map's lines, the small places.
3. Tests; before and after pictures against QA's.
4. `ground-combat.md`, `original-bugs.md`, row 8.2, `handoff.md`; PR; merge
   once Windows and Linux pass.

Which planet a landing goes to is a turn rule, and gets a PR of its own.
