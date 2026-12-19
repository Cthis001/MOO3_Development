# Handoff: loading the original's saves, QA v13 (7.5, 2026-12-19)

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in one place,
[`docs/project-plan.md`](docs/project-plan.md). Older handoffs:
`git show 4daaa90:handoff.md` (7.11, with the note on the local builds),
`git show aeb72f9:handoff.md` (7.10), `git show fbb33bd:handoff.md`.

## What this thread did

QA report v13 loaded the original's turn-1 autosave in the original and
in the port (main `c1a8499`, an older build) and listed four gaps. The
save it used is on the Linux PC and I could not reach it (no SSH there),
so I worked with this PC's turn-1 saves (`HUMAN  Turn 0001.gam`, whose
original screens are in `MOO3_RE/observed/screens`, and
`AutoSaveHistory/AutoSave_00001.gam`).

* **Home star name (Harian/Ungal).** Not an import bug. The save's
  capital and names load right (Unuk, as the original's capture). The
  QA build drew the map upside down, so the star at the screen's centre
  was another one; PR 428 fixed that on main.
* **Task forces (one reserve of 6).** Real. The original forms a
  person's `StartingTaskForces` on turn 1 in `tAIMilitary_v9`
  (`0x6242e0`), after the turn-1 save is written. Loading a turn-1 save
  now forms them (`GameState::open_turn_forming`): Colony Task Force and
  two Scout Task Forces, the three system ships left in reserve.
* **Income (+13 against +36).** Real. The ledger's Orion Senate trade
  (`+0x338`) was not read; it is now. Turn 1: +41 against the original's
  +40. The finance adviser's maintenance is the units' cost before the
  starting task forces form (`kept_unit_upkeep`), 1 AU as the original.
* **Research (24 against 25).** Not seen here: the port shows the save's
  research (`+0x110`), 12 on turn 1 as the original's top bar. Needs
  QA's save to look at.
* **Turn-2 Senate bill news.** Already on main (PR 425). A turn-1 save
  whose person has a seat gets `BillProposed` on turn 2. The Windows
  autosave's person has no seat, so it rightly gets none.

`cargo run --release -p moo3-client --example gam_dump -- SAVE.gam`
(`--all`, `--turn`) prints what the port makes of a save beside the
save's own fields.

## What is next

* The fleet list shows the home system's three system ships as one
  "Reserves" row; the original names that row after the system
  ("Harian"). That is the Fleets screen's thread.
* The ledger's split of turn 1's spending still differs (military grants
  25 against 33, grants to planets 82 against 77): the finance adviser's
  plan, part of 7.4's economy gaps.
* Get QA's `AutoSave_00001.gam` and `AutoSave_00002.gam` from the Linux
  PC onto this PC (e.g. into `MOO3_RE/qa13/`) to check research and the
  names on that game.
* Plan "Next up" is unchanged: 7.8 (a playable game) first.
