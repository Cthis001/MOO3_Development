# Handoff: a notch of the wheel goes as far as the original's (row 7.14), 2026-12-25

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoff before
(first contact) is in
[`docs/handoffs/first-contact/`](docs/handoffs/first-contact/handoff.md):
its "Left" still stands, as do the older handoffs it names.

## What this thread did

Plan and cause: [`docs/plans/wheel-distance.md`](docs/plans/wheel-distance.md).
Rule: `ui-layouts.md`, "Lists that scroll by pixels".

* A notch moves a pixel list's thumb 5 pixels times `MouseWheelSensitivity`
  (4), so as far as four clicks on the arrow. The setting is in `Settings.ini`
  under the original's name (`Options::wheel`); the map's zoom takes it too.
* Lists of whole lines (Planets, FLEETS, Combat Scheduler, End Game) go one
  line a notch whatever the setting. They did already.
* An open drop-down's thumb goes 20 pixels too, and its lines follow.
* The wheel now works over the Technology panes and matrix, the encyclopedia,
  Master's notes, the new game's blurb, the fleet panel and the network games.
* In `main.rs` the wheel event has `by` (the notch, for lists of lines) and
  `far` (presses of an arrow, for lists that go by pixels).

## Left

* An open drop-down shows whole lines; the original's cuts them at the edges.
* A panel over MULTI-PLAYER SETUP keeps the wheel from the games list. What
  the original does then was not read.
* `MOO3_RE/wheel611/live.py` drives a client window with posted input. Set
  `OLD=1` for the main checkout's build; without it the worktree's runs.
