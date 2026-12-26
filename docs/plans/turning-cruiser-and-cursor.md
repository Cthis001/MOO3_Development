# Plan of execution: the still cruiser and the cursor's place (row 7.14, 2026-12-25)

QA, build a1a52ac, on two differences:

1. MILITARY INFO, SPACE (KLACKON turn 200, Voross III): the orbital station
   OrbCruIF209 turns in both games; StrLcrIF109, the Light Cruiser in the
   I.F. Det, turns in the original and stands still in the port.
2. The empire name box: the original's blinking line is about one letter to the
   right of the name's end, the port's right at it.

Steps:

1. Read the original for each: the picked ship's display (`0x57a6f0`), the
   cursor (`0x72ea40`, `0x72fcf0`) and where the box's words come from
   (`0x4276d0`).
2. Fix what differs, a test first for each.
3. Pictures before and after at 800 by 600; format, clippy, all tests here with the
   install; `ui-layouts.md`, `3d-models.md`, the plan's row, `handoff.md`; one PR.

## Result

* **The cruiser.** The layout has the display at 0 degrees a second. The game sets
  its own when a ship is picked (`0x57affa` to `0x57b024`): 40 degrees a second
  about the upright, tilted 20 degrees, half a pixel a voxel. They are the task force
  window's figures (`0x4df490`), which the port already used there. Both now
  take them from `planet_screen::SHIP_POSE`. The station is another kind of
  display (`QSMDISPL`), which always turned.
* **The cursor.** The rule in the port was right: the line stands after the words.
  The words differ. Every race's name ends in a space in the original's strings
  (`RACE4_00 TRILARIAN `), and the empire name box starts with it, space and all. The
  original's own saves show it (`KLACKON  Turn 0200.gam`, two spaces). The
  port cut the space off. The box now starts with the name as the strings have it, in
  RACE PICKS too. The game still gets the name without it, as before.
