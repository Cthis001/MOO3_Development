# Plan: ship pictures and banners on the star map (row 7.14)

QA compared build 0501f88 with the original on the KLACKON turn 200 save:

1. The fleets at Achird and Tania are pale with a lighter arrow; the port's are darker.
2. With Borders on, Quinnipiac's banner is light grey; the port's is dark teal and
   see-through. The Klackon banner has a faint lighter gradient the port lacks.

Steps:

1. Read the map's drawing (`0x5688c0`), its queue and its picture drawers in the original,
   and measure QA's pictures against them.
2. Failing tests without the install where possible, then the fix. Client only.
3. Rules into `ui-layouts.md`, oddities into `original-bugs.md`, plan row, handoff.
4. fmt, clippy, client tests with the install, and both views in the running client
   beside QA's pictures, on merged main.

## Causes

Neither is a state of a task force or of an empire.

* **The clouds' light falls on ships and banners too.** The original adds the nebulae
  after the stars, banners and ship pictures, and tests no depth. Achird's and Tania's
  fleets, and the "gradient" on the Klackon banners, are cloud. The port added the clouds
  after the stars only. Star names are drawn last in both.
* **A picture with a colour gives only its brightness** (`0x747280`). The port multiplied
  the teal frame by the grey, and the flags and border stars by their colours.
* `coloured`, the port's version of that drawer, took the picture's brightness before the
  loader has multiplied it by its alpha, and left out the loader's rounding.
* **A capital counts as a base** (`0x6a33a0`), found in the last look at QA's pictures:
  the original has the line-and-dots frame at every capital, grey at another empire's
  (Orion, Amoont). The port drew the plain capital frame, never grey.

The rules: `ui-layouts.md`, "What the map draws over what, and pictures in a colour".
