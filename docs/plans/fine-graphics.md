# Plan: five small drawing gaps against the original (row 7.14), 2026-12-24

Source: QA's zoomed pictures of main 345925b beside the original, KLACKON
at turn 200. The font, its 4/3 size, the borders and the icons already match.

| # | Screen | Original | Port |
|---|---|---|---|
| 1 | Finance BUDGET | `3,942 AU` | `4004 AU` |
| 2 | Planets list | a clear, textured planet, evenly lit | a dark ball, nearly flat |
| 3a | SHIP DESIGN, Battle Cruiser / Orbital Star Base | the star base's model | the ship of that size |
| 3b | SHIP DESIGN tabs | slants 45 degrees, plain dark gap between | slants stretched wide, a pale patch behind CURRENT DESIGNS |
| 4 | Technology, SCHOOL sliders | green from the left arrow to the marker | dark track only; marker about 5 px further right |
| 5 | Top bar | treasury on a solid grey-blue piece with 45-degree ends | the ends stretched over the whole piece, stars showing through |

3b and 5 look like one cause: a picture stretched whole where the original
keeps its corners (smart stretch).

## Steps

1. Trace each in the exe before any code; the exe decides, pictures confirm.
   * 1: `0x4220a0`, `0x421950`; `amounts::grouped` is already there. The
     Planets list's AU line stays plain digits (`0x4c9e70`, mode 0).
   * 2: what `0x4c9e70` puts in the row's ring: a ready picture or a drawn
     ball, which map, and its light. Port: `Hud::planet_globe`,
     `Canvas::globe` (shared with battles and the planet screen: do not
     change those unless the trace says they share it).
   * 3a: which model `_voxel` gets for a class (`0x516b40` and what fills the
     `VOXLDISP`). Port: `main_screen.rs`, `DESIGN_MODEL`.
   * 3b, 5: the hooks of the tabs and of the top bar's treasury piece, and
     how the exe draws them (`0x733b80`, `0x734460`). Port: `screen.rs`.
   * 4: what fills the bar behind `FndLvThm` and the marker's place
     (`0x458440` and the line filler in `0x458de7`). Port:
     `main_screen::school_lines`.
2. A failing test first for each, then the fix.
3. Treasury digits: measure both pictures after 5's fix; change the size only
   if the digits really differ at the same scale.
4. Screenshots of the same save before and after, beside QA's pictures of the
   original. Look at every other screen that uses a changed drawing rule.
5. Format, clippy, tests. Install tests against main's result (nine of
   `tests/original.rs` fail on main already).
6. `ui-layouts.md`, `project-plan.md` (7.14), a fresh `handoff.md`, one PR,
   merged when Windows and Linux are green.

## Not here

The amounts themselves, the per-turn data and any change to the sim.
