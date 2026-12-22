# Handoff: both fleets stay in view (QA row 8.1), 2026-12-22

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoff before (the
battle view's recheck, whose open points still stand unless named here) is
`git show ef6426d:handoff.md`.

## What this thread did

Branch `claude/project-thread-7m256d`. Plan:
[`docs/plans/8.1-battle-camera.md`](docs/plans/8.1-battle-camera.md).

* **Cause.** The port had the computer lead a side until its owner gave an
  order. In the original a side someone controls has no movement at all
  until told: "A side someone controls" in
  `docs/reverse-engineering/combat-and-columns.md`.
* **Fix.** COMMIT on Control Combat or Watch sends `Command::TakePart` and
  plays the turn again with it. A controlled side holds its place, fires at
  what is in range and never retreats by itself.
* **Camera.** Traced; the port's was already right. Nothing was added.
* **Pinell** (QA's turn-200 KLACKON save): controlled with no order 0 of 11
  left, as the original; ceded or watched 1 of 11. Over 24 other seeds a
  controlled fleet lost all 11 each time.

## Saves and network

Save version 10, protocol 12. Older saves load and play on to the same
hashes (two 90-turn games, 100 turns further with both builds). Older builds
cannot read new saves.

## Not done

* QA's frames of the original mid-volley were not at hand here, only a
  description: purple clouds, violet-white bolts, yellow and red numbers over
  the task force. The port shows the same kinds; the pictures themselves were
  not set side by side, and the original was not run here. The
  first hit there is at 12 seconds; in the port it depends on the roll for
  the start places (0 to 85 seconds over 24 seeds, 57 on this save).
* A task force on the move or attacking fires at anything in range; the
  original's only at missiles and fighters.
* A computer side's system ships chase; the original's orbit.
* The follow keys (row 9.29).

## Checked

* fmt, clippy and the workspace tests pass without the install; the client,
  net and data tests pass with it. With the install, the same six
  tests of `moo3-sim/tests/original.rs` fail as before (row 9.55).
* Pinell at 0, 3, 6, 10, 20, 30, 45 seconds and through a volley (66 to 78),
  with `--click` and in the played window (1920 by 1200): both formations
  stay in place on screen. Pictures: `MOO3_RE/cam81/shots`
  (`before_after.png`, `sheet_window.png`, `sheet_v.png`).
