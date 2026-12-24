# Handoff: the SitRep's technology link (8.8), 2026-12-24

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). This work follows the
section 9 work (PR 508, row 9.32). The handoffs before are
`git show a83be52:handoff.md` (save lists) and `git show acfa810:handoff.md` (FLEETS
counts; next: Pinell's Enemy Strength, row 8.1); their "Next" and "Left" still stand,
as do the older ones they name.

## What this thread did

Plan: [`docs/plans/8.8-sitrep-tech-link.md`](docs/plans/8.8-sitrep-tech-link.md).
Findings: [`ui-layouts.md`](docs/reverse-engineering/ui-layouts.md), "A technology
followed from the SitRep (8.8)". The case is "Spies have stolen the Sub-Light
Drives technologies from us!" in the KLACKON save of turn 200.

* Strings are found whatever the case of their key (`Strings::get`), as in the
  original. About 90 technologies had no description before, on every screen that
  shows one.
* A scroll bar the layout marks (`0x40` in its thumb's flags) goes while
  everything fits, on every screen that scrolls through `View::scroll`.
* `View::raise` draws in the order given; the technology screen puts its panel,
  then the open tab, over the shut one.
* A followed technology's row goes to the top of the matrix.
* The rows' levels, Catalyst Design and the heading's level came with 9.32.

The save's own test needs `MOO3_INSTALL_DIR` and `MOO3_KLACKON_SAVE` (the path of
`KLACKON_Turn_0200.gam`); without them it is skipped.

## Leads

* The Victory screen has the same tab drawing: `Victory_screen`, `2` and `3` list
  the panel over the shut tabs, the port keeps the first one's order. The code
  that opens those tabs was not read.
* In the original a scroll bar without the mark keeps its track and greys its
  arrows when everything fits (`0x706c10`). The port does that only for the lists
  named in `View::greyed` and `View::still`.
* Not looked at on screen: the other screens whose descriptions and scroll bars these
  fixes change. Only the automated tests cover them.
