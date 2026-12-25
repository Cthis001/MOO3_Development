# Handoff: panels that can be dragged, and the last controls (row 7.14), 2026-12-25

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](../../project-plan.md). The handoff before
(Multi-player Setup is LAN and IP Address only) is in
[`docs/handoffs/multiplayer-setup-lan-only/`](../../handoffs/multiplayer-setup-lan-only/handoff.md):
its "Left" still stands, and so do the older handoffs it names.

## What this thread did

Plan and outcome:
[`docs/plans/panel-dragging-and-last-controls.md`](../../plans/panel-dragging-and-last-controls.md).
Client only: no turn rule, order, protocol or save change.

* The fleets panel and the star system screen's FORCES and ECONOMICS panels
  can be dragged (`moo3_client::panel_drag`). Everything on them goes along.
* The expeditions on Victory's STATUS tab stay in their box, with a working
  scroll bar and wheel.
* The top bar's estimate follows an empire tax change at once.
* The unrest slider on Finance's BUDGET tab has its three cost marks.

## Left

* The half see-through copy of a held panel shows the panel's own pictures. The
  original's is taken off the screen, so it also has what shows round the
  panel's corners.
* QA could check in the original what was only read in its code: a click on
  ECONOMICS moves it 3 pixels left; a press on a list's track there both pages
  the list and picks the panel up; where the unrest marks stand on a save with
  medium and low unrest.
* The other small differences in
  [`docs/parity/controls-audit.md`](../../parity/controls-audit.md) are as they
  were.
