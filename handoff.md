# Handoff: Resolving Remaining Space Combats, scheduler defaults, battle staging fixes (8.1, 8.2), 2026-12-21

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in one place,
[`docs/project-plan.md`](docs/project-plan.md) (rows 8.1 and 8.2). The
previous handoffs: battle staging (8.1, 8.2), `git show 3d01db2:handoff.md`;
star panel (8.3), `git show 3cb03f9:handoff.md`; Senate tab and SitRep
wording (8.5, 8.6), `git show 6678bcc:handoff.md`.

## What this thread did

One PR from branch `claude/project-thread-wwmynj`, in two parts (two commits), not merged (merging needs cthis's yes). No player build.

**Part 1: the "Resolving Remaining Space
Combats" screen and the scheduler's default.**

- Traced in the exe (write-up: `docs/reverse-engineering/ui-layouts.md`,
  "Resolving Remaining Space Combats"): the screen is
  `CombatSchedulerScreen.dat`'s `waiting` panel (`pic_waitingbkgd`, text
  at 164,138, string `SCHWAIT0`), opened by `0x4883d0`. The original's
  NEXT PHASE (`0x484c60`) opens it once every battle of the player's is
  resolved, else asks `CEDEALL`; CEDE ALL (`0x484d20`) cedes and commits
  the rest and opens it. The turn tick (`0x4b6430`) takes it down when
  every battle is resolved and moves to bombardment (`SCHWAIT1`), then
  ground (`SCHWAIT2`). No count or progress.
- Client: the panel now also shows after NEXT PHASE or CEDE ALL, once the
  battles the player chose to see are closed (`Hud::resolve_after`). In
  `--screenshot` runs it shows after the click that put it up, and is gone
  by the next click.
- Text hooks' field 9 is the words' opacity (`0x72db40`):
  `screen::text_opacity`. Only this panel's text has one below 1 (0.65),
  which is why the original's words are lavender. Port and original now
  match: `C:\Users\c_thi\MOO3_RE\resolving\compare_orig_port.png`.
- Combat Scheduler rows start on Cede Control, as `0x4746c0` gives (2
  unless the empire chose). The COMBAT ACTION buttons follow `0x4d0a50`
  in both games (Intercept + Hold for fleets meeting where neither has
  planets; Assault + Intercept + Blockade attacking a home): no change.

**Part 2: `--battle` follow-ups.**

- `--battle invade` adds an escort (`moo3_sim::staging::escort`): ships of
  the attacker's most-armed warship design in its other staged task force
  until its ships at the target carry 3 times the defender's hull points
  (at most 200). Not in the troops' task force, which a landing disbands
  before the space battle.
- Staging skipped the New Orions only by luck (their home had no planet of
  theirs in the fixture); with the original's rules it picked Orion. Now
  it skips them by id.
- `--battle` with neither `--load` nor `--galaxy` is refused with a clear
  message: the test galaxy a new game gets then has no planets or ships.
  The sim also says so (`staging_refuses_a_galaxy_with_no_planets`).

## How it was checked

- `driver.sh check` with `MOO3_INSTALL_DIR` (and `cargo test --workspace --no-fail-fast`): fmt, clippy
  clean; all tests pass except six in `moo3-sim/tests/original.rs` that
  compare with the install's `AutoSaveHistory` (`AutoSave_00195`/`196`),
  which cthis's own play has overwritten (not touched here).
- Part 2's new tests: `staged_invasions_bring_an_escort_that_wins`,
  `real_staged_invasions_win_their_space_battle` (real rules, defender
  given 25 more warships: the escort wins, 0 lost, 29 enemy lost, ground
  battle fought), `staging_refuses_a_galaxy_with_no_planets`.
- Screenshots in `C:\Users\c_thi\MOO3_RE\resolving`: `sched.png` (rows on
  Cede Control), `after_next.png` (the panel after NEXT PHASE),
  `control_next.png` (Control Combat, then NEXT PHASE: the battle),
  `compare_orig_port.png`, `load100_invade_after.png` (turn-100 save).

## What is left / seen

- On the turn-100 autosave the staged invasion's space battle is a DRAW at
  the time limit (escort 0 lost, Khanvonno 14 of 30 lost), also with twice
  the escort: the other defenders are not reached in time. The ground
  combat window opens. Worth a look in 8.1's QA (retreats? range?).
- Not ported from the original's scheduler: per-battle COMMIT and the
  CEDEALL question (the port fights the turn before the scheduler shows),
  the panel's sound and twinkling stars, the bombardment and ground
  versions, and its real length (it lasts until the others' battles end;
  the port shows it 0.8 seconds).
- The six `original.rs` tests need saves from `MOO3_RE\longrun` instead of
  the install's overwritten `AutoSaveHistory`.
