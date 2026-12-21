# Handoff: two parallel threads, 2026-12-21

Two threads ran in parallel; both notes are kept. Part 1: Resolving
Remaining Space Combats and battle staging fixes (8.1, 8.2, PR #467).
Part 2: Planets screen A to D (7.10, PR #465).

## Part 1: Resolving Remaining Space Combats, scheduler defaults, battle staging fixes (8.1, 8.2)

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in one place,
[`docs/project-plan.md`](docs/project-plan.md) (rows 8.1 and 8.2). The
previous handoffs: battle staging (8.1, 8.2), `git show 3d01db2:handoff.md`;
star panel (8.3), `git show 3cb03f9:handoff.md`; Senate tab and SitRep
wording (8.5, 8.6), `git show 6678bcc:handoff.md`.

### What this thread did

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

### How it was checked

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

### What is left / seen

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

## Part 2: Planets screen, parts A to D (7.10), 2026-12-21

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in one place,
[`docs/project-plan.md`](docs/project-plan.md) (rows 7.10 and 5.10). The
previous handoffs: battle staging (8.1, 8.2), `git show 3d01db2:handoff.md`
(its open points on 8.2's landing order are still open); star panel (8.3),
`git show 3cb03f9:handoff.md`; Senate tab and SitRep wording (8.5, 8.6),
`git show 6678bcc:handoff.md`; QA report v16 (7.14), `git show a7455b6:handoff.md`.

### What this thread did

cthis asked for the planets screen first. Four parts, one commit each, all
in one PR (#465) because the thread may push only to
`claude/project-thread-4mcs1r`. No player build was made. Traces are in
`docs/reverse-engineering/ui-layouts.md`.

- **A, LOCATION map** (`7d731ca`): the original's background dust
  (`0x566900`, new `dust.rs`, the galaxy's `settings` now kept), the
  picked star's marker and name, glows 1.1 larger. No drag or zoom: the
  original's map takes no input in that mode.
- **B, planet information** (`ed7d771`): every field the sim supplies
  (fertility, shipyard, specials, production, test tubes, research points,
  DEA employment, productivity) and the REVENUE box as `0x576ac0` sums it
  (new `spending::planet_spending` with expenses by kind). Tax arrows send
  order 4 a percent at a time, 0 to 45%; Planet Econ AI sends order 72.
- **C, PLANETARY INFRASTRUCTURE** (`73a6d93`): the list of PLANETARY: and
  REGION n: with people, buildings, areas and zoned places; ADD TO REGION
  zones a place for the drop-down's kind (order 62), changes a planned
  place, or replaces an area of another kind (order 103); REMOVE THIS ITEM
  marks an area to be pulled down (order 2) or clears a place. Queued
  orders show at once.
- **D, build list** (this commit): CURRENT BUILD ORDER entries take a click
  to pick and a click on another to move the picked one there
  (`MoveBuild`, as the original's drop at `0x575b40`); with an entry
  picked BUILD ITEM reads SCRAP ITEM and removes it (`RemoveBuild`,
  `0x5750e0`); the lock `LckMltQR` sends `SetRepeat` (order 102,
  `0x576460`).

### How it was checked

- `driver.sh check` exit 0. Client tests with the install: 206 pass,
  including new checks for each part's orders being accepted by the sim.
- Before/after screenshots of the turn-100 autosave in
  `C:\Users\c_thi\MOO3_RE\planets1` (`after_loc*`, `after_info*`,
  `after_infra*`, `after_buildlist.png`).
- The sim's save-gated tests (`moo3-sim/tests/original.rs`) failed during
  this thread because cthis was playing the original and its
  `SaveGameFiles` autosaves changed mid-run; nothing in the sim's rules
  changed here (only a refactor of `production_points`). Rerun them with
  the original closed.

### Left open (next)

- Planets screen: RENAME, the ENVIRONMENT and DEMOGRAPHIC panels, the
  planets row on the list, `DEACnTmp` icons, terrain pictures, fertility
  icons and area outputs, REMOVE for buildings (orders `0x19`-`0x1b`), the
  build list's lock picture (its click works), right-click picking,
  UNSCRAP, details for a picked entry, security buildings in the list.
- cthis's wider ask: the 8.x verifications and the rest of their error
  list (plan section 5).
