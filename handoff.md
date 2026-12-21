# Handoff: three parallel threads, 2026-12-21

Three threads ran in parallel; all notes are kept. Part 1: RE audit (new plan section 9, PR #468). Part 2: Shipyards SHIP DESIGN and FLEETS tabs (8.7, PR #469). Part 3: staged invasion "no combat", END TURN freeze, build stamp (8.2, PR #470).

## Part 1: RE audit, the original's reverse engineering against the port (2026-12-21)

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in one place,
[`docs/project-plan.md`](docs/project-plan.md) (new section 9). The previous
handoff (two threads: Resolving Remaining Space Combats, 8.1 and 8.2, PR
#467; Planets screen A to D, 7.10, PR #465) is `git show 27c7266:handoff.md`;
its "left open" lists are now rows 8.1, 8.2 and 9.25.

### What this thread did

cthis asked for a bottom-up comparison of everything the reverse engineering
found with where the port is, the plan updated with the findings, threads
set to work on them, and a list of what cannot be resolved for cthis to
review. Docs only: no code, no player build. Branch
`claude/project-thread-pq4d5m`, pushed, no PR opened, nothing merged.

- Ran `tools/re/coverage.py` and `cut_sheet.py` again on main: refreshed
  `docs/parity/function-coverage.md` and `function-cut-sheet.md`.
- Listed every asset of the install (3,776 game files in the loose folders
  and eleven `.mob` archives) against what the port loads; every one of the
  43 layout files and 509 layouts against what the client opens; and swept
  every RE write-up, `original-bugs.md`, `manual-vs-game.md`, the decisions,
  designs and plan for open items, each checked against `crates/`.
- Wrote:
  - [`docs/parity/re-audit-2026-12-21.md`](docs/parity/re-audit-2026-12-21.md):
    the findings with sources (write-up section, exe address).
  - [`docs/parity/re-audit-unresolvable.md`](docs/parity/re-audit-unresolvable.md):
    30 items for cthis (U-01 to U-30): 3 cannot be done (GameSpy,
    `Victory0_1.aif`, `textdrawA`), 5 about assets and screens the original
    never uses, 9 traces that may never succeed, 13 decisions.
  - Plan section 9 (rows 9.1 to 9.43) and "Next up" item 6.
- Working files are in `C:\Users\c_thi\MOO3_RE\re_audit_2026-12-21`
  (`assets-unused.tsv` lists all 1,996 unused files; `re-open-items.md`
  every rule item with its source; `screens-audit.md`; `assets-audit.md`
  with every layout the port opens; `function_coverage.tsv`).

### Main numbers

- Rule functions: 2,523. Cited 1,224 (includes 153 Covered verdicts), Gap
  29 (in 8.9, 8.10, 8.12), N/A 47, same data 50, unchecked 260 of 150
  bytes or more (8.1 to 8.8) and 913 under 150 bytes (listed nowhere until
  now: 9.39, 9.40). 2,288 exe functions are not classified at all (9.42).
- Assets: 1,780 used, 1,979 unused, 17 unsure. Unused by kind: pictures
  1,542, movies 150, sounds 181, 3D models 38, layout files 18,
  spreadsheets 29, cursors 18, `.ifl` 3. Biggest groups: diplomacy
  ambassadors (about 500: `Movies.mob` and `Sound/Political` are never
  opened), starbases and doom stars (190, no QSM reader), battle effects
  (about 215), ground unit and bombardment pictures (about 200), small
  planet surfaces (145).
- Screens: 43; 12 ported, 26 partial, 5 not ported (end game, task force
  creation, rollover help, hot keys, network disconnected box).
- Rule items open outside screens: 153, 45 of them in no plan row before.

### The new rows, for starting threads (one row per thread)

- 9.1 Docs: notes out of date (plan rows, a verdict, write-ups) (S)
- 9.2 Direct: blockades (M)
- 9.3 Direct: planet governor goals and colony build choices (M)
- 9.4 Direct: computer settling, scouting and defence (L)
- 9.5 Direct: computer money and policy (S)
- 9.6 Direct: peoples and migration (M)
- 9.7 Direct: economy details, incl. pulling down buildings (L)
- 9.8 Direct: unrest and revolts (M)
- 9.9 Direct: diplomacy and Senate rules (trade research points lost) (M)
- 9.10 Direct: reports the sim never posts (M)
- 9.11 Direct: espionage rules (S)
- 9.12 Direct: space combat fire (L)
- 9.13 Direct: space combat movement and missions (L)
- 9.14 Assets: starbases and doom stars, QSM reader (L)
- 9.15 Assets: battle effects and sounds (L)
- 9.16 Screen: ground combat and bombardment presentation (L)
- 9.17 Direct: ground combat rules (after the staged invasion thread) (M)
- 9.18 Screen: diplomacy exchange screen and the ambassador's text (L)
- 9.19 Assets: ambassador clips, voices and portraits (after 9.18) (L)
- 9.20 Screen: end game screen and race pictures (M)
- 9.21 Screen: rollover help text (M)
- 9.22 Screen: hot keys panel (M)
- 9.23 Screen: task force creation screen (after the Shipyards thread) (L)
- 9.24 Screen: planet screen panels (L)
- 9.25 Screen: Planets screen leftovers from 7.10 (M)
- 9.26 Screen: star system screen battle and queue panels (M)
- 9.27 Screen: galaxy map leftovers (M)
- 9.28 Assets: mouse cursors (S)
- 9.29 Screen: space combat frame (M)
- 9.30 Screen: interface sounds, SitRep, encyclopedia details (M)
- 9.31 Screen: personnel and intelligence panels and pictures (M)
- 9.32 Screen: Technology, Empire and Victory leftovers (M)
- 9.33 Direct: network screens and host migration (with 4.12) (L)
- 9.34 Direct: save import leftovers (M)
- 9.35 Direct: events, Antarans and leaders (M)
- 9.36 Direct: ships and task forces (after the Shipyards thread) (M)
- 9.37 Direct: fog of war in the sim (L)
- 9.38 Verify: 14 spreadsheets no code reads (S)
- 9.39 Verify: 375 small functions, Direct areas (L)
- 9.40 Verify: 538 small functions, QA areas (L)
- 9.41 Verify: 50 same-data functions (S)
- 9.42 Verify: triage of 2,288 unclassified functions (L)
- 9.43 Direct: options saved but doing nothing (S)

Suggested order: plan section 5, item 6.

### Notes for the next threads

- The name test for layouts misses panels the port draws by hand without
  naming them; each screen row should check the client before building.
- Some "unused" pictures count as used only because an opened layout names
  them (237); where the port hides that rect they are still not drawn.
- Row 8.9's "spy office orders 11 and 12" Gap may be stale (the sim has
  `SpyItem`, `SpyOperations`, `SpyRisk`); 9.1 rechecks it.

## Part 2: Shipyards SHIP DESIGN tabs and FLEETS tab (8.7), 2026-12-21

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in one place,
[`docs/project-plan.md`](docs/project-plan.md) (row 8.7). Previous
handoffs: Resolving Remaining Space Combats and Planets screen A to D
(8.1, 8.2, 7.10), `git show 27c7266:handoff.md`; battle staging,
`git show 3d01db2:handoff.md`; star panel (8.3), `git show 3cb03f9:handoff.md`.

### What this thread did

One PR from branch `claude/shipyards-tabs-87`, not merged (merging needs
cthis's yes). No player build. Plan: `docs/plans/8.7-shipyards.md`. Exe
trace: `docs/reverse-engineering/ui-layouts.md`, "Shipyards: the design
tabs and FLEETS, traced again (8.7)".

- **SHIP DESIGN opens on NEW DESIGN.** `0x90b084` starts at 1 and 1 is
  NEW DESIGN (`0x5179f0` sets it and fills the NEW DESIGN page with
  `0x517320`); PR 462 read it the other way round. NEW DESIGN starts as a
  copy of the empire's last design with a generated name (`SysCorOut077`).
- **Both tabs' lower panes as the original.** The part list is the
  original's bucket (`0x5094c0`): armour line, then `NN name`, at most
  24 lines. CURRENT DESIGNS picks a design and its armour line, shows the
  Size/Class/Mission/Cost/speed lines (`0x5006a0`), CLEAR QUEUED, and greys
  CONFIRM.
- **Shared code, same commit:** a picked part is lit and greys +, - and
  REMOVE by its kind (`0x516630`); the size and mission ALL filters and
  Hide Obsolete work; MARK OBSOLETE queues the new order
  `Command::SetDesignObsolete` (tag 95; the AI's command `0x51`); the
  capacity reads `used / capacity - 1` as the original (bug 91 in
  `docs/original-bugs.md`).
- **FLEETS tab:** the first line is picked when none is (`0x515440`), so
  the ship list fills; costs are cut to whole numbers (fx_to_int); ship
  rows of obsolete designs say OBSOLETE in red (`SDSRPLIO`); a ship row
  click picks it; the six ship buttons show for the Reserves and system
  lines only (`0x515a70`; none for the Delay Box).

Screenshots of the turn-100 save (`MOO3_RE\longrun\AutoSave_00100.gam`),
before and after: `C:\Users\c_thi\MOO3_RE\shipyards87\` (`before_*`,
`afterB_*` after the design tabs, `afterC_*` after FLEETS; `shots.sh`
takes them). Originals: `docs/Screenshot Audit/Project Screenshots/Shipyard Button/`.

### Left for the next thread (row 8.7)

- **The six ship buttons** (Scrap Ship, Scrap Design, Scrap Obsolete,
  Cancel One, Cancel Design, Cancel All) stay greyed: in the original they
  only mark counts in the client (`0x512a00` to `0x512a60`, "SCRAP: n")
  sent with the turn, and the sim has no per-ship scrap order yet (see the
  8.9 gap orders 56, 76, 84).
- **No OBSOLETE marks in the turn-100 save:** the port does not read a
  design's obsolete flag from the original's saves, so the original's red
  OBSOLETE rows (its Fleets_reserves screenshot) do not show until a
  design is marked in the port.
- **SELECTED ITEM INFORMATION** is empty: the original fills it from
  description templates (`0x500b80`, `0x516290`), not ported.
- The Stealth filter box (stays ALL), MARK OBSOLETE with Shift (`+0x114`),
  and a size or class change keeping the draft's parts.

### Checks

`driver.sh check` with `MOO3_INSTALL_DIR`: see the PR. Save-gated
`moo3-sim/tests/original.rs` failures come from overwritten autosaves and
are known; not chased.

## Part 3: staged invasion "no combat", END TURN freeze, build stamp (8.2), 2026-12-21

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in one place,
[`docs/project-plan.md`](docs/project-plan.md) (row 8.2). The previous
handoffs: Resolving screen and staging escort (8.1, 8.2) together with the
Planets screen A to D (7.10), `git show 27c7266:handoff.md` (its open
points on the Planets screen, the scheduler and the six `original.rs`
tests are still open); battle staging, `git show 3d01db2:handoff.md`.

### What this thread did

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

### How it was checked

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

### Left open (next)

- The staged space battle is still a DRAW by one runaway ship; the
  original's pursuit and placement are not compared (8.1).
- The ground battle is lost (12 units against the home garrison): more
  troops for staging if the QA wants a won invasion.
- Not checked against the original: whether its window also blocks while
  a turn resolves (it shows the scheduler's panel).
- From the last handoff: Planets screen remainder (7.10), the six
  `original.rs` tests, per-battle COMMIT and CEDEALL (8.1).
