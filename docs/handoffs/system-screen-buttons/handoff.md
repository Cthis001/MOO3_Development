# Handoff: the star system screen's buttons and clicks (row 9.26), 2026-12-24

Status lives in [`docs/project-plan.md`](../../project-plan.md).

## What this thread did

Plan: [`docs/plans/system-screen-buttons.md`](../../plans/system-screen-buttons.md),
from QA copy B's points 127 to 132. The rules, read from the original's
program: `docs/reverse-engineering/ui-layouts.md`, "Star system screen", under
Clicks, The star's box, FORCES, and The FORCES buttons with no planet picked.

* CREATE GROUND TRANSPORT and GO TO TASK FORCE CREATION are lit only at the
  capital's system or one with a Mobilization Center.
* The planet screen opens on a double click on one's own planet; a slow second
  click does nothing. A double click on the star goes back to the map.
* SEND COLONY and SEND OUTPOST stay as the last planet left them when the star
  is clicked; SET MIGRATION is grey while no planet is picked.
* The star's box has the original's class, units and decimals, its name in the
  black bar, and shows on FORCES too, with RENAME.
* A star the player has not explored can not be entered with a double click.
  That is why Orion refuses; nothing asks about Orion itself.
* The question after SEND OUTPOST is cut at its rect's edge, as QA's picture
  has it.

## Left

* Star slot `0x34`, which greys SEND COLONY and SEND OUTPOST as FORCES opens,
  was read as "no planets there"; not confirmed.
* The port alone settles a free planet, or lands troops, on a slow second click
  on it. The original gives no order there.
* In the original the question fades in and out; the port's stands still.

## For the next QA

* A star with a hostile empire's force and none of one's own planets, FORCES
  opened with nothing picked: SEND COLONY should be grey, SEND OUTPOST lit.
* Click a planet on the colony list, then the star: CANCEL COLONY stays.
