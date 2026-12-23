# Handoff: the ORION SENATE tab (row 8.5), 2026-12-23

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoffs
before are `git show 8a1ec29:handoff.md` (QA round 15 screens) and
`git show 6dbbf4b:handoff.md` (SHIP TASK FORCE finished, the star panel):
their "Left" and "For the next QA" still stand, and so do the older ones they
name.

## What this thread did

Branch `claude/project-thread-mchlty`. Plan:
[`docs/plans/8.5-senate-cast-your-vote.md`](docs/plans/8.5-senate-cast-your-vote.md);
write-up: `docs/reverse-engineering/ui-layouts.md`, "Foreign office: Orion
Senate".

* `senate_screen.rs` (new): the LAWS and BILLS lists with icons, colours by
  state and wrapped names, and the CAST YOUR VOTE panel. It replaces the
  stand-ins in `main_screen.rs`.
* The save import reads each member's votes, the punishments and the
  president (`GameState::from_original`). A port save of a game begun from
  an original `.gam` may not load after this, since a save is replayed turn by
  turn from the import. Load the `.gam` again instead.
* A law's name comes from its `Title` string, here and in the SitRep.
* One fault of the original recorded, bug 120.

**Why a click on a bill did nothing for QA:** the panel opened at the place
the layout parks it, behind the BILLS box. The original slides it over the
chamber.

**The chamber picture was right:** the original picks one of five at random
each session; QA's wide view is `pic_senate04`.

## Left

* The law panel (a click on a law); traced, addresses in the write-up.
* The panel's 15-frame slide, and the SitRep's link that opens a bill.
* A save made during an election loads without its two candidates or the
  ballots cast.

## For the next QA

The original was not run for this. On the turn-200 KLACKON save, compare the
height of a two-line row, the CAST YOUR VOTE tab's top edge, and the panel
after a bill is seconded (the vote buttons, and how a cast vote is greyed).
