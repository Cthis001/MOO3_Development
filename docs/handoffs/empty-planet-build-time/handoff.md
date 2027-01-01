# Handoff: the build time of a planet that builds nothing (row 9.65, bug 235), 2027-01-01

Status lives in [`docs/project-plan.md`](../../project-plan.md).

## What this thread did

[Plan and outcome](../../plans/empty-planet-build-time.md). QA saw "Space Environment Module, 2147483647 trn."
in the Planets list. The original's code gives the same number in the same case, so that list is unchanged.

* The number means: the queue gets money, but the planet has no industry to turn it into points. With no
  money the line says "0 trn.", as Achird III's does in both programs.
* All four places where the original shows a build time are in the table in
  [`ui-layouts.md`](../../reverse-engineering/ui-layouts.md), "The AU, Unrest and Build Queue lines".
* **Improvements under way** on the planet screen said "-- turns" whenever they got no points. Original games now
  say what the original says (`economics::turns_said`): the huge number with money but no industry, "0 turns" for a
  building without money, nothing for an economy area without money. 1.3 keeps "-- turns". Screen text only.
* New row 235 in [`original-bugs.md`](../../original-bugs.md).

## Left

* **cthis decides what 1.3 shows** in the Planets list for such a planet. Until then both versions show the number.
* Past the queue's fourth entry the original's table ends: by the code a building says "0 turns" and an area
  "-1 turns" even with points. The port does not copy that.

## Not checked

* The number was read in the original's code, not seen on its screen: no original save with such a planet was looked for.

## Traps

* `--slot` picks the player only for the original's saves. A network save of the port opens for whoever's
  waiting orders it holds (`SaveGame::saved_by`), else for the first person. To picture the other player's
  screens, write a copy of the save with an empty `waiting` of theirs.
* `disc9/all.asm` lacks some functions (`0x69a410`, `0x69ba20` on); `tools/re/disasm.py` reads them.
