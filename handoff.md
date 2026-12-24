# Handoff: the Planets tab's drop-down lists, 2026-12-24

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoff before is
`git show df74a18:handoff.md` (Ship Design's item panels, 8.7). What it and the
ones it names list as left, next or for the next QA still stands.

## What this thread did

Row 7.14, plan and outcome:
[`docs/plans/planets-dropdowns.md`](docs/plans/planets-dropdowns.md). Rules:
[`ui-layouts.md`](docs/reverse-engineering/ui-layouts.md), DDMENUTX and "The
four boxes".

* The Planets screen's four boxes open their lists above them. They are the
  only boxes in the original that ask for that. Every other box opens down
  unless its list would reach the foot of the 800x600 screen and fits above.
* PRIMARY and SECONDARY list the original's 17 sorts and each one sorts.
* VIEW BY lists Dominant and 19 species. The pick changes the habitability
  arrow, the fertility word and the gravity colour, the Terraform Zone and
  Fertility sorts and the Similar Environment filter.

## Left

* In the original VIEW BY also changes the most population a planet can hold
  (`0x4cbc60`). PR 514 was changing that figure, so it waits for it.
* The colours of the fertility and minerals words (`0x4c9e20`, `0x4c9dd0`)
  are not drawn.
* The planet lines round industry and research; the original cuts the
  fraction off.
* A list with a scroll bar sits 1 pixel off the original's place.

## For the next QA

Compare the order of each sort, and the arrow and fertility words under a
VIEW BY species, with the original on the turn-200 KLACKON save. The rules
come from the original's code; only the lists' words and places were compared
with what QA saw.
