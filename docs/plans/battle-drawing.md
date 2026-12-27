# Plan: what a battle costs to draw, and its last looks (8.1, 9.14, 9.43)

1. Measure a battle in a 3834 by 2037 window: processor time and memory, paused, playing
   and zoomed in.
2. Draw a paused battle only when something on it changed, and never the map behind a battle.
   Keep the command panel's own pictures and words: drawing them took longer than the field.
3. Send each new picture of the field to the texture of the last one, as large, instead of
   making a texture 25 times a second.
4. A station in the battle's list has its race's icon.
5. Planets turn as the original's: only at the highest space combat detail, once in 200
   seconds.
6. No stars behind a battle: the original has none.
7. Measure again; run the tests; try both in a window.

Measured on 2026-12-26 (processor cores, on a busy PC; memory stayed at about 500 MB):

| | Before | After |
|---|---|---|
| Playing | 0.77 | 0.46 to 0.51 |
| Paused | 0.77 | 0.05 |
| Zoomed in, paused | 0.76 | 0.07 |
| Zoomed in, playing | 0.82 | 0.49 to 0.63 |
