# Handoff: the SitRep's list (row 7.14), 2026-12-24

Status lives in [`docs/project-plan.md`](../../project-plan.md). Plan and
figures: [`docs/plans/sitrep-scrolling.md`](../../plans/sitrep-scrolling.md).

## What this thread did

* "Finished constructions are not reported" was a false alarm: the port tells
  about as many as the original's saves, further down the list.
* The SitRep's list moves by pixels with a thumb, cuts reports at its box and
  stops with its last report at the foot (`Hud::sitrep_items`,
  `sitrep::stacked`, `scroll_bar::Bar`).

## Left

* The military queues finish three more items than the original on turns 201
  and 202 of the KLACKON game (16 for 13, 12 for 9). Not traced.
* Planet screen's structure list: single buildings' yields differ from the
  original's (Achird I region 4: Industry DEA minerals -10 and industry +31,
  original +59 and -19 in the other order; Space Port +344 against +462),
  though the planet's totals are equal. Other code, not looked at.
