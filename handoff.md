# Handoff: upcoming possibilities, 2026-12-24

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoff before is
`git show df74a181:handoff.md` (Ship Design's item panels). What it and the ones
it names list as left, next or for the next QA still stands.

## What this thread did

Plan and outcome: [`docs/plans/upcoming-possibilities.md`](docs/plans/upcoming-possibilities.md).
Rules: [`ui-layouts.md`](docs/reverse-engineering/ui-layouts.md), "What the
list holds".

The Technology screen's UPCOMING POSSIBILITIES lists two at most, by the ids'
last letters, and leaves out technologies tagged `HIDETHIS` (a sort tag, not
part of the id). The MATRIX tab reads the same tag now. All six schools match
the original on the turn-200 KLACKON save; a test checks them.

## Left

* The RESEARCH ITEMS list skips `HIDETHIS` technologies in the original
  (`0x4595b6`); the port's `research_item_apps` does not.
* The sim's `research::map_key` still orders technologies, schools and fields
  otherwise than the original (row 7.11). It decides the order projects open
  and roll in, so changing it changes games and golden hashes.
