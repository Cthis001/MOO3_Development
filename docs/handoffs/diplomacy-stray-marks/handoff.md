# Handoff: stray marks in diplomacy messages (row 8.4), 2026-12-25

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](../../project-plan.md). The handoffs before
([the gift's message](../../handoffs/gift-message/handoff.md),
[battles called off](../../handoffs/called-off-battles-network/handoff.md),
[the wheel](../../handoffs/wheel-distance/handoff.md),
[first contact](../../handoffs/first-contact/handoff.md),
[DEA figures](../../handoffs/dea-output-figures/handoff.md)) still stand for
what they list under "Left", as do the older ones they name.

## What this thread did

Plan and outcome:
[`docs/plans/diplomacy-stray-marks.md`](../../plans/diplomacy-stray-marks.md).

* 'ambassador, ponders . ". We desire' is the original's own: its program adds
  each piece as written, and 8 of its 80 proposal formats join pieces whose
  marks clash. One proposal, gift or exchange in ten reads so (bug 117).
* The game's words did not change. Two tests now hold the joins.
* QA should not report these marks again: a space before a stop, `. ". We`, or
  `. . We`.

## Left

* This is read in the program. Nobody has a picture of such a message in the
  original; about one proposal in ten there should show it.
