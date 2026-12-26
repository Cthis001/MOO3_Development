# The star under the pointer lights up (row 7.14)

QA, KLACKON turn 200: in the original a star under the pointer grows, and its
name drops and gets smaller. In the port nothing happens.

## What the original does (read from the program)

* `0x567c00`, once a frame: the star nearest the pointer within 16 pixels of
  the 800 by 600 screen is the one under it (`+0xc0`), whoever holds it and
  explored or not. A ship picture nearer still (`+0xc4`) takes its place, and
  no star is. This is the star a click picks; no button is asked, so a right
  click adds nothing.
* While the pointer is on something over the map the last one stays.
* `0x5688c0` draws that star's picture 0.4 of its own size larger
  (`0x90f2f0`), at every zoom. There is no other picture and no glow of its
  own: the picture's halo grows with it.
* Its name is 10 high, not 12 (`0x90f224`), its foot 15 below the foot of the
  larger picture (`+0xf`). Other names stand 15 below a picture 0.4 smaller
  than theirs. A name still needs a zoom above 2.5 and a star the map names.
* The name of the star picked is drawn too, under its panel. The port left it
  out.
* The ship picture under the pointer grows by the same 0.4 (ported before).

## Steps

1. Tests that fail: size, name height and foot of a lit star; which star is lit
   (unexplored too, a nearer ship picture, over a panel); the picked star's name.
2. `Hud::point_map` finds what is under the pointer for the window and for
   `--hover`; `map_stars` draws the lit star. Asked again when the map moves
   under a pointer that rests.
3. Pictures beside QA's of the original.
4. `ui-layouts.md`, row 7.14, `handoff.md`; PR; merge once Windows and Linux
   pass.
