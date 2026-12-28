# Handoff: rows of scrolled lists on the original's pixel (row 7.14), 2026-12-28

Status lives in [`docs/project-plan.md`](../../project-plan.md).

## What this thread did

[Plan](../../plans/list-rows-pixel.md). How it goes, with the measured table: "Lists that scroll by pixels" in
[`ui-layouts.md`](../../reverse-engineering/ui-layouts.md). Client only: no turn rule, order, protocol or save
change.

* Every list that scrolls by pixels now shows its rows on the pixel the original does. Two things were off: the
  original cuts a row's place on the screen to a whole pixel where the port rounded, and an arrow, the wheel and
  the track go by the height of the bar's track, which the port took as 30 less than the box for every list. The
  layouts give each its own (27, 28, 29 or 32 less).
* `scroll_bar::Fit` holds the track and where the box starts; `Fit::within` takes both from the box's `Area`,
  `Fit::in_layout` from the layout. The few figures written in the code are held against the layouts by a test.
* Measured in the running original: a Master's note, Technology's information and MATRIX, HISTORY's empires,
  the SitRep, the encyclopedia's topics, LOAD GAME and a planet's build items.

## Left

* The parts list of SHIP DESIGN, SPECIALS, the leaders' and spies' lists, the Senate's, the race screens' and
  the network games' follow the layouts and the same code, and were not seen scrolling in the original.
* HISTORY's graph across cuts as the lists do; it was not measured.

## Traps

* LOAD GAME's box starts at 221.5, SAVE GAME's at 221: the same list shows a pixel apart.
* Two rects of a layout can share a name (`MatrxRct`, `TFrcsRct`): `screen::room_and_track` takes the one with
  the `SCRRHOOK`.
* Scripts are in `MOO3_RE/rowpix`: `hooks.py` reads every live scroll box of the running original from its
  memory, `o1.py`/`o2.py` press the arrows there and write `rec.json`, `p1.py` plays the same in the port.
