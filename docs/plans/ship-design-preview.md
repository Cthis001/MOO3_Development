# Plan: SHIP DESIGN's turning ship and SELECTED ITEM INFORMATION (row 8.7), 2026-12-25

Source: QA on build 787f9cf, KLACKON turn 200, a Destroyer / Starship / Short
Range Attack made by AUTO-BUILD, beside the original.

| # | Original | Port |
|---|---|---|
| 1 | the ship has bright green parts | brownish; perhaps another model |
| 2 | DESIGN CONFIRMED leaves the last part's details up | the pane is empty |
| 3 | CURRENT DESIGNS opens on "02 Hellfire Cannon" | on the armour line |
| 4 | the pane has no scroll bar while its lines fit (seen in the same pictures) | greyed arrows |

## What the exe and the pictures say

1. **Same model, palette and light; turned the wrong way.** The model is one
   file for each race family (`ins_all50.vsx`, `shp03`) with its own palette.
   There is no texture, glow or environment map, and nothing else depends on
   the species. `0x7b4960(4, 0, 5)` finds its three axes left-handed and
   clears `+0x7c`, and then `0x7b4bd0` turns every angle round. The port left
   that out: a tilt of 340 is 20 degrees toward the other side, and the ship
   turns the other way about. So another side of it showed, without the green
   parts. Drawn with the angles turned round, the model lies over both of QA's
   pictures of the original, light and colours too.
2. **The pane is only written** when a line is lit (`0x516630`): by a click, or
   as `0x516b40` lists the parts and comes to line `0x958e84`. CONFIRM leaves
   `0x516b40` before that, so the words stay. The port emptied its pane after
   REMOVE ITEM, which picked nothing; the original keeps the line, or the one
   above when it was the last (`0x518960`).
3. **`0x958e84` is one number for both tabs.** Only NEW DESIGN opening
   (`0x517320`) and a panel's CONFIRM set it to 0. AUTO-BUILD, CURRENT DESIGNS,
   another design, the filters and MARK OBSOLETE keep it. On a design with fewer
   lines none is lit and the pane keeps its old words.
4. The bar's thumb has `0x40` in its flags (`SHSDInfo`): it goes, arrows and
   all, while everything fits (`0x706c10`).

## Steps (tests first)

1. `model.rs`: turn the display's angles round. This is the shipyards', the
   planet's space forces' and SHIP TASK FORCE's ship; battles have code of their
   own (`0x5a9ca0`) and stay.
2. `NewDesign` keeps the picked line always, and what the pane was last given.
   CURRENT DESIGNS takes both over.
3. The pane's bar goes while its lines fit.
4. Compare with QA's pictures in the running client; write-ups, row 8.7,
   `original-bugs.md`, handoff; checks; pull request.

Nothing in the simulation or the orders changes.
