# Handoff: how many beams Tania shows (part of row 8.1), 2026-12-28

Status lives in [`docs/project-plan.md`](../../project-plan.md).

## What this thread did

[Plan and measurements](../../plans/beams-from-the-south-west.md). QA counted 603 to 640 beams in the port and 769 to 817 in
the original when the enemy starts in the south-west. **Both games fire the same number**; the port did not draw them all.
Drawing only: no rule, dice, save or protocol change, and 96 battles have the same shots and lengths as before.

* **A lost ship or fighter stays in the picture until the shot that ended it is shown**, up to two seconds after the rules have it
  lost, and is shot at until then (`volleys::shown_until`, `View::leaves`). The port took it away at once, and with it an
  eighth of all shots: 1115 a battle were shown before, 1254 now, 1257 in the original's recordings.
* **A shot's clock starts in the first picture it is in** (`0x52aec1`, `View::begin_shots`). On a slow computer a beam of a quarter
  second was dim or gone before it was drawn.
* Orders, bars and ship counts still go by the rules' moment (`View::ends`, `here`); the picture and the sound of a ship's end go
  by `leaves`.

## Left

* QA has to count anew. QA's five samples were one battle, and one with few beams: 714 are fired in it, 765 on average over 13
  dice. How many pictures a second QA's computer draws is not known, so how much of QA's gap the second fault made is not known either.
* The wreck's outline now stays up to 4.5 seconds after the last hit; the recordings say 2.1 to 4.1. Not looked at in a
  running window: checked by tests and in pictures drawn without one.

## Traps

* QA's count is of the thin beams alone (looks 101, 102 and 106), found by a line finder: fireballs hide many of them.
* `MOO3_RE/sw84`: `cnt.py` sets the shots shown beside the recordings by who fires at whom, `beams.py` counts beams,
  `tac_probe.rs` and `tania_film.rs` are the probes (examples of `moo3-net` and `moo3-client`).
* The sources here have Windows line ends: a script that edits them must keep those.
