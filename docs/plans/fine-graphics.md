# Plan: five small drawing gaps against the original (row 7.14), 2026-12-24

Status: the five gaps are fixed on this branch (see "What the exe said").
Left: the pull request.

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

## What the exe said

* 1: as guessed. `0x4220a0` writes the amounts and TOTAL SPENT with commas.
* 2: a drawn ball, but not the shared globe: `0x48e3b0` wraps the small map
  (`_s`) and its clouds, lit from the left with a floor of 20 parts of 32. The
  system screen uses the same routine, so it changed too; `Canvas::globe` did
  not (`planet_ball.rs`). Main had meanwhile got clouds and the save's own
  picture names (9.26) with a light of the port's own; the merge keeps its
  names and draws them by this trace.
* 3a: not another voxel model. `0x517720` empties the `VOXLDISP` rect for the
  class Orbital and shows a textured mesh (`.QSM`) in the `QSMDISPL` rect
  inside it, picked by `0x523630` (`mesh.rs`, `base_model.rs`).
* 3b, 5: one cause, as guessed. Bits 4 and 8 of any button's kind mean smart
  stretch (`0x733b80`, `0x734460`); the port knew it for value buttons and a
  few names only.
* 4 (main had fixed it meanwhile too; its code is kept): a `UISLDRBR` hook
  (`0x713880`) fills the bar in pure green; the marker is
  centred on its end, `share * 74 - 7` (`0x705b60`).
* Treasury digits: 9 pixels high in both at 800 by 600, so not changed.

## Not here

The amounts themselves, the per-turn data and any change to the sim.
