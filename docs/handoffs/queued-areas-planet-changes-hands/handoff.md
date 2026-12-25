# Handoff: queued areas on a planet that changes hands (row 9.96), 2026-12-25

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](../../project-plan.md). The handoff before
(seconding senate bills) is in
[`docs/handoffs/8.5-senate-seconding/`](../../handoffs/8.5-senate-seconding/handoff.md)
and this thread's first one in
[`docs/handoffs/missing-non-battle-rules/`](../../handoffs/missing-non-battle-rules/handoff.md):
their "Left" still stands, but for row 9.96, and so do the older handoffs they
name.

## What this thread did

Plan: [`docs/plans/missing-non-battle-rules.md`](../../plans/missing-non-battle-rules.md),
step 8 and "Outcome". All nine gaps outside battles of
[`docs/parity/unchecked-rule-functions.md`](../../parity/unchecked-rule-functions.md)
are settled.

* QA gave planets away in the original twice. The saves show the system seat of
  a given planet destroyed (row 9.95), and the places of its queued areas opened
  as it changes hands. The port left those queued for good; `GameState::leave`
  now opens them (`docs/reverse-engineering/breakaway.md`, "The areas in its
  queues").
* The rule the row was about (`0x6aea70`) never finds anything to free, so it is
  not ported.
* `PastRules::lost_queue_keeps_places` keeps the old way for turns of older
  saves. `PROTOCOL` is 29 (28 is #576's).

## Left

* **To check:** when a planet loses its people (Tania's 2nd to 4th planets,
  turns 202 to 205 of the KLACKON game), the original's next save shows none of
  its areas, area buildings or places, only its spaceports. The port's
  `GameState::lose` clears none of these. It may be only how the port reads a
  planet nobody owns, so look at `0x69c8b0` before changing it.
