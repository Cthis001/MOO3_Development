# Handoff: staged invasion "no combat", END TURN freeze, build stamp (8.2), 2026-12-21

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in one place,
[`docs/project-plan.md`](docs/project-plan.md) (row 8.2). The previous
handoffs: Resolving screen and staging escort (8.1, 8.2) together with the
Planets screen A to D (7.10), `git show 27c7266:handoff.md` (its open
points on the Planets screen, the scheduler and the six `original.rs`
tests are still open); battle staging, `git show 3d01db2:handoff.md`.

## What this thread did

One PR from branch `claude/project-thread-jz0fxr`, not merged (merging
needs cthis's yes). No player build.

**A. Why a staged invasion showed "no combat occurred".** Reproduced on
the turn-100 autosave (`C:\Users\c_thi\MOO3_RE\longrun\AutoSave_00100.gam`,
the one the Linux QA uses) with a scratch probe and with the client's
`--screenshot` clicks. The first turn after `--battle invade` fights
(Assault against Defend: escort 0 lost, Khanvonno 14 of 30) and the
ground combat window opens. The QA's SitRep, 131 ships against **18**,
is the *second* turn: the first took 40 seconds on the window's thread,
and the click and Enter made meanwhile ended the next turn too. In that
turn the battle is fought but sinks nothing, so it reports `SBNoFight`
(the original's rule, `0x468970`, already in `reports::battle`), and its
`turn_done` replaced the first turn's ground combat window. So the rule
was right; the double turn was the port's bug (part B).

The escort itself was one task force of 130 ships, which in the battle
is one piece chasing one enemy at a time; it ran out of time. It now
comes in as many task forces as a side brings to a battle
(`battle::MOST_TASK_FORCES` less the staged ones: 8 here): 29 of 30
sunk in the first turn. Still a DRAW at the time limit: one fast
defender ship runs from (4177,-2099) to (-14620,-16987) and is not caught
(the escort starts about 42,000 away). The next turn is won. A faster
escort design was tried (same design picked, no change).

**B. END TURN freeze and double advance.**
- Hot spot: 38 of the 40 seconds were in `battle::aim`, 1.8 million
  looks by guns with nothing in range, each taking a 128-bit Newton
  square root per enemy. Now: `battle_map::in_range` compares squares
  (exact), `length` uses a float first guess corrected to the exact floor
  root, ranges and distances are worked out once an instant (`Reach`),
  enemies are not listed into vectors, and a side's guns in a piece that
  found nothing do not look again until a shot or launch changes
  something (a look that finds nothing draws nothing). That turn: 42 s to
  1.8 s, with the same state hash (`1f789a2a5c684675`, next turn
  `3badef646907319e`) and the same battle film and reports. Tests
  `the_fast_square_root_is_the_old_one`,
  `in_range_is_the_distance_within_the_range`.
- The client plays a local turn on its own thread
  (`Session::begin_turn` / `finish_turn`, polled in `about_to_wait` by
  `App::poll_turn`); the waiting panel shows "Resolving Remaining Space
  Combats" meanwhile, clicks go to the panel, keys do nothing, and
  END TURN does nothing while a turn is played. Test
  `a_turn_on_its_thread_cannot_be_ended_twice` (also checks the turn is
  the same as one played on the caller's thread). The `--turns` and
  `--screenshot` paths still end turns on the main thread.

**C. BUILD_COMMIT.txt.** `driver.sh build` now writes
`target/release/BUILD_COMMIT.txt` (commit, subject, time; says so if the
tree had uncommitted changes), and `tools/package/package.ps1` writes one
into `target/dist` and the zip's folder before zipping. The main
checkout's stamp now says 27c7266 (PR 467), which the exes are (built
23:03 on 2026-12-20, two minutes after that merge); the old stamp is in
the scratchpad only.

## How it was checked

- `driver.sh check` with `MOO3_INSTALL_DIR`: fmt and clippy clean; the
  only failures are the six known `moo3-sim/tests/original.rs` tests
  that need the install's overwritten `AutoSaveHistory`. Full
  `cargo test --workspace --no-fail-fast` results are in the PR.
- Old against new code on the turn-100 save: identical state hashes and
  report digests (battles with film, ground, reports).
- Screenshots in `C:\Users\c_thi\MOO3_RE\invade82`: `after1.png` (the
  scheduler, Assault picked), `after2.png` (NEXT PHASE: ground combat
  window), `watch.png`, `intercept.png`/`intercept2.png` (Intercept: the
  Resolving panel, then the ground window).

## Left open (next)

- The staged space battle is still a DRAW by one runaway ship; the
  original's pursuit and placement are not compared (8.1).
- The ground battle is lost (12 units against the home garrison): more
  troops for staging if the QA wants a won invasion.
- Not checked against the original: whether its window also blocks while
  a turn resolves (it shows the scheduler's panel).
- From the last handoff: Planets screen remainder (7.10), the six
  `original.rs` tests, per-battle COMMIT and CEDEALL (8.1).
