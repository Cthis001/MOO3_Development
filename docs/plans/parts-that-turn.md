# Plan: only what turns is drawn anew (row 7.14)

Left over from [double clicks on a slow computer](planet-list-clicks.md): with LOCATION and a
picked planet the Planets list was laid out whole every 66 ms for its marker, and the game
once used 3.1 GB there with software drawing.

1. Measure a layout, a drawing and the memory over time, on the graphics card and on Windows'
   software drawing.
2. Note what a layout draws that turns, find it among the layout's pictures, and on a step put
   only its next picture there. Where it is not found exactly, lay out as before.
3. Find what holds the memory and bound it.
4. Compare each step with a whole layout at the same moment, on every screen with such a part.
5. Tests, the handoff, merge on green Windows and Linux.

## Measured (KLACKON turn 200, 3840x2054 window)

| | Before | After |
|---|---|---|
| A step of the marker, graphics card | about 150 ms, 0.8 core | about 2 ms, 0.07 core |
| Memory, graphics card | 470 MB, steady | 460 MB, steady |
| Memory, software drawing, LOCATION | about 100 MB more a layout, 11 GB when stopped | about 680 MB, steady |
| Memory, software drawing, the moving map | about 130 MB more each 10 s | 500 MB, steady |

In an 800x600 window software drawing was steady before too (1.1 GB): a drawing took under a
second. Over that, wgpu stops waiting for the window (`FRAME_TIMEOUT_MS`), and on Direct3D 12
the next drawing went out all the same, so unfinished ones piled up with all they hold.
With whole layouts and new textures forced, the bound alone keeps the memory steady (1.1 GB).

Each step matched a whole layout exactly, pictures and words, in the Planets list, the ship
designer, on a selected star, in the star system and on the planet screen.

## Then: the treasury's pulse, the ambassadors, battles

6. The pulse of the treasury while in debt and a talking ambassador's picture go the same way
   (`Part::Pulse`, `Part::Talking`); the clock of each stays its own. Each step matched a whole
   layout exactly: the pulse on the map and in the Foreign Office, the ambassador there.
7. Measure a battle and write down what it would take.

| 3840x2054 window, graphics card | Before | After |
|---|---|---|
| A talking ambassador | 0.8 core | 0.2 core |
| The map with the treasury pulsing | not measured | 0.02 core |
| A space battle | | 0.55 core, 500 MB steady (not changed) |

A battle is one picture of the whole window made on the processor 25 times a second, so there
is no small part to draw alone. It is left to the space battle work (see `handoff.md`).
