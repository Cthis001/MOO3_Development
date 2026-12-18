# Handoff: in-game screens match the original (7.10, 2026-12-18)

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in one place,
[`docs/project-plan.md`](docs/project-plan.md). Older handoffs:
`git show fbb33bd:handoff.md` (to 2026-12-18) and `git show bdad1b5:handoff.md`.

## What this thread did

I fixed the in-game screens flagged by QA reports v4, v5 and v8, one PR
for each item, PRs 410 to 427 (plan row 7.10 lists them). Every one was traced in
`moo3.exe`; the write-ups are in `docs/reverse-engineering/ui-layouts.md`
(the "QA v4", "QA v5" and "QA v8" sections) and `senate.md`.

### Screen tools added

* `View::tints` (`screen.rs`) multiplies a picture's RGB. It can be keyed
  by:
  * `name`;
  * `name#n`;
  * `name/picture`, which is checked first, so a frame tile can be kept
    white.

  The original colours its white frames, lines and flags this way.
* `screen::lay_out_node_at` draws a list row's template once per row.
  These lists draw their rows this way:
  * Victory HISTORY (`history_rows`);
  * Shipyards FLEETS (`fleet_items`, 34-high `FleetList_ForceItem` with
    `FleetList_VarTF` or `VarRes`);
  * the DIPLOMACY in-box (`inbox_boxes`).
* A text whose flags carry `0x200` now breaks into lines even when it
  shares a rect with other texts. The Antaran X descriptions need this.

### Sim change

`senate.rs` and `state.rs`:

* a law the senate puts forward now tells every member (`BillProposed`);
* a loaded original save keeps the senate's law countdown (`+0x3c`),
  election flag (`+0x40`) and term (`+0x54`).

Before this, the first law came a turn late.

### Checked, no change

* QUICK GAME and the idle main-menu portrait: PR 409 fixed them.
* The Victory naval counts were already filled. The flags were added.

## What is next

* Row 7.10's "Left" list. None of it blocks play.
* The Finance ledger surplus (36 against 13 in QA v5) is on row 7.4's
  list. It is a sim figure.
* Plan "Next up" is unchanged: 7.8 (a playable game) first.

## Notes for the next thread

* The QA saves are `MOO3_RE/longrun/AutoSave_00080.gam` and
  `MOO3_RE/savegames_backup/HUMAN  Turn 0001.gam`. To check a screen, run:
  `moo3-client --load <save> --open <Frame> --click x,y --screenshot f.bmp --mute --no-movies`.
* The macOS CI job often fails with "not acquired by Runner". Re-run it
  with `gh run rerun <id> --failed`.
* Scratch from this thread is in `%TEMP%/qa4` and `MOO3_RE/out/qa4_*`.
  None of it is in the repo.
