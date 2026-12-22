# Handoff: the battle view's recheck (QA row 8.1), 2026-12-22

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoff before (the
combat screens, whose open points still stand) is
`git show 5833bd4:handoff.md`.

## What this thread did

Branch `claude/project-thread-8i8nk9`. Plan:
[`docs/plans/8.1-battle-view-finish.md`](docs/plans/8.1-battle-view-finish.md).

* **Timer.** `import_game` reads the save header's `settings[0]` (seconds,
  -1 for no limit) into the game's settings. QA's KLACKON save has 600. An
  unplayed battle of an imported game now stops at half of its own timer.
* **Command panel.** `hud.lead` was set once before the click loop of a
  `--screenshot` run, so a turn ended by `--click` never got the panel. The
  played window always had it, also in build 5833bd4.
* **Shots and hits.** Traced and redrawn: "Weapons' pictures" in
  `docs/reverse-engineering/combat-and-columns.md`. QA's pale sparkles were
  the first volley's bolts, drawn five times too large.
* **Damage numbers** always worked: they rise over whatever was hit, and in
  Pinell's first half minute that is a planet right of what the camera
  shows. Pan to it, or look near the end.
* **NEXT PHASE**: `0x484c60` asks CEDEALL while any row's state (`+0x28`) is
  below 7, as the port does.

The film has a new event, `Happening::Burst` (a missile that landed). It
changes no battle, save or state hash.

## Saves

A port save made from an imported game keeps the timer in its own settings.
One made before this has 5 minutes there, still loads to the same hash, and
keeps 5:00; load the `.gam` again for the save's own timer. The test
`an_original_save_loads_plays_and_saves` checks both.

## Not done

* Pinell ends 1/11, the original's 0/11, played, watched or ceded, with
  either timer: the last ship gets away. Whether the original counts ships
  that retreated as left is not traced.
* A planet's or base's class (the size of its hits) and the original's
  explosion of a lost ship; the port's own stand in.
* START NEW GAME's "no limit" box for the combat timer: `0x4538b0` applies
  the one for combats per turn but was not seen to apply this one. Not
  followed up, so not in `docs/original-bugs.md`.
* No picture of the original at the same moment of a volley was at hand:
  the hits rest on the decompilation.

## Checked

* fmt, clippy and the workspace tests pass without the install; the client,
  data and net tests pass with it. With the install, six tests of
  `moo3-sim/tests/original.rs` fail, as before this work (row 9.55).
* On the QA scene with `--click` and in the played window (1920 by 1200):
  panel, 10:00, bolts, beams, hits and numbers. Pictures:
  `MOO3_RE/bv81/shots` (`fx_before_after.png`, `beam.png`, `win.png`).
