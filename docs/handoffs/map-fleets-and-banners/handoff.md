# Handoff: lists that scroll by pixels; before it planet marks, infrastructure foot, BACK under ECONOMICS (row 7.14), 2026-12-25

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](../../project-plan.md). The handoff before (ships and banners on
the star map) is this file in commit `121d29bb`; what it left open is below.

## What this thread did

* **Every list and text whose original bar is the pixel kind now has it** (`scroll_bar::Bar`):
  an arrow or a notch moves the thumb five pixels and the list by its part of the way,
  the track a box's height, and rows are cut at the box. QA's case: Voross III's REGIONS
  AND STRUCTURES, six notches and fourteen arrows. Two causes: the planet screen, the
  treaty matrix and the leaders took three steps a notch, and all of these lists went by
  whole rows. The list of them, and the rule: `ui-layouts.md`, "Lists that scroll by pixels".
* One step for each turn of the wheel, however far (`wheel_notch`).
* **The picked star's panel lets clicks through** but for its two buttons, so a star under
  it can be picked or sent to (Achird and Tegmine). A click on a ship picture lets the
  star go. The right button drags the map from anywhere. Rule: `ui-layouts.md`, "What
  takes a press on it".
* **That panel's "Ships" is counted as the panel is made**, not while it is up: Achird stays
  at 14 as a force is formed there, also on a click on Achird or `b`, and says 15 once
  closed and opened again, or at the next turn. Rule: `ui-layouts.md`, "The selected
  star's panel".

* **The extra icon at Pinell III** was `ico_sys_colshipSent`. The original draws it for a
  planet on the viewer's list of colony targets and asks nothing about ships; the port
  also drew it for a colony ship under way. `system_screen::orbit_marks` goes by the lists
  only. No turn rule changed. Rule and addresses: `ui-layouts.md`, "What shows a pick",
  whose old note was wrong.
* **PLANETARY INFRASTRUCTURE's foot** (`planet_screen/structures.rs`, `Foot`): the words and
  the button follow the last region, area or zoned place picked; other lines leave them.
  When each button works is the original's too. Table: `ui-layouts.md`, "The foot of
  REGIONS AND STRUCTURES".
* `homeworld::RegionFigures` has `farms_reach`, a figure for the screen only.
* A lit block has its tile's own colour.
* **BACK and the arrows** were drawn over every open panel, hiding ECONOMICS' heading. They
  now lie under the panels, darkened by half, and do nothing while one is open, nor does
  RENAME. Rule: `ui-layouts.md`, "Planet information".
* **RACE PICKS' details** have their bar: a description that wraps asks for a line more, so
  the list is taller than its box. Rule: `ui-layouts.md`, "Race picks (CUSTOMIZE)".

## Left

* For QA in the original: form a force at Achird, click an empty spot, then Achird. By the
  code it says 15 then; only the 14 with the panel up has been seen.
* The star panel's list has no bar in the port: lines past the box's foot are left out.

* The shipyards' FLEETS lists go by whole lines, as the original's; only where a dragged
  thumb rounds differs. The Combat Scheduler and End Game are whole-line lists too.
* The wheel does nothing over the Technology panes, the encyclopedia, Master's notes and
  the new game's blurb in the port; the original's bars take it there.

* The list's ground is a little lighter in the original only because it keeps pictures in
  16-bit colour. Matching that would change every picture of the game, so it is a choice
  to make for the whole look, not done here.
* The half dark BACK and arrows beside a panel are read from the code; no picture of the
  original in that state was at hand. The keys `.` and `,` still go to the next planet
  while a panel is open; what the original does then was not read.
* A click on the PLANETARY: heading does nothing in the port; the original's lets the
  picked line go.
* From the thread before: the ballot's flags and the ring of a planet with only a settler
  were not seen in the running client; the black over HISTORY's rows that are not picked is
  the port's own; where the original draws a star's ETA and the picked star's marker, over
  or under the clouds, was not read.
