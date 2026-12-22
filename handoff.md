# Handoff: six parallel threads, 2026-12-21 and 22

Five threads ran in parallel; all notes are kept. Part 1: computer money and policy (9.5, PR #473). Part 2: out-of-date notes (9.1, PR #471). Part 3: staged invasion "no combat", END TURN freeze, build stamp (8.2, PR #470). Part 4: Diplomacy and Senate rule gaps (9.9, PR #472). Part 5: unrest and revolts (9.8, PR #474). Part 6: cthis's answers to the RE audit's U-01 to U-30 (PR #475).

## Part 6: cthis's answers to the RE audit's open items (U-01 to U-30), 2026-12-22

Docs only, on branch `claude/project-thread-pq4d5m` (PR #475, not merged: merging needs cthis's
yes). cthis went through every item of
[`docs/parity/re-audit-unresolvable.md`](docs/parity/re-audit-unresolvable.md) in the project
thread; each row there now ends with **Decision (cthis, 2026-12-22)**, his words quoted, and where
it leads. Today's answers win over earlier notes in the same row.

### Plan changes ([`docs/project-plan.md`](docs/project-plan.md))

- New section **10. "1.3 plans"** (unfinished parts of the original, finished as original-bug
  fixes; none starts until the port reproduces the original stably, U-18): 10.1 the PopMap urban
  overlay (Deferred: likely a later mod), 10.2 ignoring a Senate law (trace first), 10.3 buildings
  that stop working (Deferred, design), 10.4 unrest from military spending and tech advances, 10.5
  the stale garrison lists' fix.
- New section **11. "2.0 plans"**: 11.1 Social Relations, 11.2 War Office, 11.3 Reserves screens
  from the original's unused layouts, without IFP (mock-ups in `MOO3_RE\re_audit_2026-12-21\u08`).
- New section 9 rows (9.44 is PR #477's): 9.45 the general Ghidra search's named targets, 9.46
  remove GameSpy and design internet play through Steam or Discord, 9.47 `textdrawD` and the radio
  report's misnamed voice tags, 9.48 per-planet battle reports, 9.49 outposts unowned as the
  original, 9.50 breakaways reuse a dead empire's slot with its history kept, 9.51 diplomacy roll
  timing as the original, 9.52 reproduce the stale garrison lists, 9.53 developer switches as
  command-line flags, 9.54 convert the Bink movies so FFmpeg is not needed, 9.55 point
  `original.rs` tests at `MOO3_RE\longrun`.
- Changed: 8.8 (task force leaders and `LeaderStats` reader, else N/A), 9.20 (`pic_<race>2` are the
  START NEW GAME portraits), 9.42 (find where the unclassified functions link up).

### Other docs

- [`docs/original-bugs.md`](docs/original-bugs.md): rows 96 (PopMap overlay), 97 (no law can be
  ignored), 100 (buildings never stop working), 101 (stale garrison lists), 102 (cork screw beam's
  one frame); row 6 points to 10.4; "Fixed rather than kept" lists the radio tags (9.47). Rows 98
  and 99 are PR #477's.
- U-07 and the audit's asset list: PopMap and `default*` point to row 96; frame tiles may be used
  by the port's scaled screens.
- `docs/rules/manual-vs-game.md` "Data quirks" item 7: the old proposal replaced by cthis's U-19
  decision.
- `docs/reverse-engineering/ground-combat.md`: when the campaign-complete radio lines play, and the
  tags the tables misname.
- Outside the repo: `MOO3_RE\re_audit_2026-12-21\u07` (U-07 pictures), `popmap` (overlay
  mock-ups), `u08` (the unused screens drawn by the port's layout renderer).

### For the next thread

- Three U-10 searches were handed to their own thread: the holy-war `+0x30` == 3 case (cthis: a
  dedicated deep dive on war losses; "holy war doesn't make sense"), the trade star sets
  `+0x35c` / `+0x39c` (hint: the sibling border and threatened sets `+0x37c` / `+0x36c` in ai.md
  "The two star lists"), and what agreements 27 and 28 exchange (PR #477, row 9.44).
- PR #477 and this PR both change the U-10 line of `re-audit-unresolvable.md`; whichever merges
  second resolves that one line.
- U-01 asks to remove "all reference to gamespy": row 9.46 covers the code and the port's docs; ask
  cthis whether the RE notes that describe the original's exe keep their mention.

## Part 1: computer money and policy (9.5), 2026-12-21

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in one place,
[`docs/project-plan.md`](docs/project-plan.md) (row 9.5 is Done). The
previous handoff (RE audit, plan section 9, PR #468; Shipyards 8.7, PR
#469) is `git show 0fbe66c:handoff.md`; its list of section 9 rows and the
suggested order are still the guide.

### What this thread did

One PR from branch `claude/project-thread-my63hx`, not merged (merging
needs cthis's yes). No player build. Exe traces were run with the Ghidra
scripts; their output is in `C:\Users\c_thi\MOO3_RE\out\r95`.

1. **Spy money's one more spy: ported.** Empire `+0x350`/`+0x354` is the
   research goal's tag that order 19 stores (`0x674c30` case `0x13`). An
   empire with a goal wants one spy more when it wants any (`0x61fa20`):
   `finance_ai::Spies::goal`.
2. **Tribute: ported, and the old note was wrong.** Each tribute has an
   amount (`Message::tribute`): a kept promise pays the item's worth to the
   sender over 18 (`0x5baba0`), an accepted surrender makes one from the
   sender's taxes (`0x5c9630`, `0x5c97d0`), the AI's own pronouncements
   carry 0. Each turn the payer's `+0x340` and the receiver's `+0x33c`
   grow by it (`Empire::tribute_paid`, `tribute_received`). The adviser
   makes the paid total item 7 and sends it with order 59
   (`Command::TributeBudget`, tag 96); slot 78 pays item 7, so the payer
   pays its whole total every turn and the receiver gets nothing
   (original-bugs 92; 93 is the asked-for promise paying two thirds).
   `cash_flow`, the adviser's net and `budget_available` count them. Saves'
   totals, item 7 and each message's amount are read in. All hashed only
   when not 0, so games without tribute hash as before.
3. **Multiplayer pinned bands: nothing to port.** The test read as "more
   than one person" is the turn counter (`1 < [0x9d8d94] + 0xa`), which
   the port's person branch already does. Bands stay open: nothing files
   requests 59 and 60.
4. **Bankruptcy flag: nothing to port.** `0x636880` calls a planet's slot
   281 (its value), not the empire's. The empire's count is worked out
   only at the end of the turn and in the AI's step 8, both ported.
5. **Government and oppression: nothing to port.** The order 1 and 8
   builders are reached only from the player's screens.

Docs: ai.md, breakaway.md, diplomacy.md ("Tribute (9.5)"),
original-bugs.md (92, 93), the re-audit's 9.5 entry, plan row 9.5.

Checks: `cargo test -p moo3-sim` (all pass), `cargo clippy --workspace
--all-targets -- -D warnings`, `cargo fmt --check`; with the install's
rules, galaxy E 250 turns `--verify` matched every turn and galaxy D 150
turns on 4 machines agreed.

### For cthis or the next thread

- Kept on purpose: a tribute payer's treasury loses the tribute paid over
  the whole game every turn (original-bugs 92). A game where the computer
  pays tribute for long will drain that empire; say if this should be
  fixed instead.
- Not traced: who files the requests of kinds 59 and 60 that pin budget
  bands, and when empire slot 9 (`0x672960`, which clears the tribute
  totals) runs.
- The headless games do not show whether tribute came up; the unit tests
  cover the paths.

## Part 2: plan 9.1, out-of-date notes (2026-12-21)

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The previous handoff (the RE
audit, PR #468, and Shipyards 8.7, PR #469) is `git show 0fbe66c:handoff.md`.

### What this thread did

Plan row 9.1: the notes that the RE audit
([`docs/parity/re-audit-2026-12-21.md`](docs/parity/re-audit-2026-12-21.md),
section 6) found out of date. Docs and code comments only: no behaviour
change, no player build. Each item was checked against the code first.

- **Plan rows**: 3.6 and 3.8 (piracy and harvester unrest are in:
  `piracy.rs`, `harvesters.rs`, read by `homeworld.rs`); 4.7 (a dropped
  empire set to `Controller::Ai` gets `ai::orders` each turn); 6.7 (the
  Senate election and Antaran X movies play: `TurnReport::movies`,
  `TURN_MOVIES`, `antarans.rs`); 8.9 (79 Covered, 12 Gaps); 8.10 (42
  Covered, 14 Gaps).
- **Function verdicts** (`docs/parity/function-verdicts.tsv`):
  - `0x659fd0` (new scouts from free ships) was wrongly Covered: now a Gap.
    `ai.rs` `scout` only sends explorer task forces it already has. The
    stale citation in `settling.rs` is gone. The code is row 9.4's.
  - `0x67d500` (order `0xb`, buy an office item) and `0x679650` (order
    `0xc`, operation points and their cost, two arguments) are Covered:
    `Command::SpyItem` and `Command::SpyOperations`, cited in `spies.rs`.
    The old note called `0x679650` "per-empire risk". The decompile shows
    order `0xc` with two values, which matches `spies.md`'s table
    (`+0x58`, `+0x5c`). Risk is order `0xd` (`Command::SpyRisk`).
  - `function-coverage.md` and `function-cut-sheet.md` were made again
    with `tools/re/coverage.py` and `cut_sheet.py`.
- **Write-ups**: new-orions.md (designs from `StartShips.txt` species 19,
  smackdown, AI and Guardian are in), breakaway.md and victory.md "Not
  ported", save-files.md and `docs/design/save-import.md` (spies load,
  #361), research.md "Not yet" (all of it is in now), ground-combat.md
  (passes 25 and 31 ported; the AI recruits), 3d-models.md (ships drawn in
  battle; debris not yet), ai.md "Ordering ships" (turn-1 colony ships
  and local defence run) and the `+0x350` note, economy-turn.md
  (buildings are ported), star-system-generation.md (asteroids).
- **Code comments**: `governor.rs` header (the seats are scored),
  `finance_ai.rs` (`+0x350`), `military_ai.rs` (`land_or_bombard`),
  `system.rs` (star names, nebulae, asteroids), `spies.rs` header.

### Where the audit was wrong or only half right

- `finance_ai.rs` `+0x350`: the comment was out of date, since the port
  now sets the field (`Empire::research_goal`, order 19). But
  `spies_wanted` still does not add the extra spy when it is set. That
  is a code gap, already in row 9.5 ("the spy money's one-more-spy
  test"). The comment and ai.md now say so.
- `military_ai.rs` "no battles at planets yet": battles do take in planets
  now (`planet_combat`). But `land_or_bombard` still runs with the
  computer's orders each turn, not after a battle at a planet as in the
  original. The comment says that now. No plan row names this yet.
- `system.rs` asteroids: there is nothing to port. The original never
  reads `AsteroidFieldProb` or the `AsteroidSize` tables.
- `spies.rs` header: most of the list is in. Still left (row 9.11): the
  other spy effects on the ground unit pool (`0x67bba0` to `0x67be80`)
  and spy risk's relation and ranking terms.

### Next

Row 9.1 is done. The other rows of section 9 are untouched by this thread.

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

## Part 4: plan row 9.9, diplomacy and Senate rule gaps (2026-12-21)

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in one place,
[`docs/project-plan.md`](docs/project-plan.md). The previous handoff (the RE
audit, PR #468, and the Shipyards tabs, PR #469) is
`git show 0fbe66c:handoff.md`.

### What this thread did

Ported the seven Diplomacy and Senate gaps the RE audit found
([`docs/parity/re-audit-2026-12-21.md`](docs/parity/re-audit-2026-12-21.md),
"Diplomacy and Senate"), following
[`docs/plans/9.9-diplomacy-senate.md`](docs/plans/9.9-diplomacy-senate.md).
Branch `claude/project-thread-hpm27i`, one PR, not merged (merging needs
cthis's yes). No player build.

1. **`MoralOutrage` on ending an enforced peace** (`0x5b34a0`, `0x5befa0`).
   `start_war` returns whether a peace was held; `take_effect` hands back an
   `Outrage`; `diplomacy::end_enforced_peace` applies row 0
   (`EndEnforcedPeace`), halved with cause, by senate seats
   (`Party::member`), from `diplomacy_turn`, `keep_promise` and `join_wars`.
   The original passes the constant chance 1, so it applies on a roll of 1
   in 100: kept, `original-bugs.md` row 95. Also ported, because the gap
   needs it: each relation turn drops the peace agreed (`+0x2c`) once the
   enforced peace is over and the stance is not war (`0x5b2420`); the port
   kept it for ever before.
2. **Trade and senate research points reach research.** They were added
   after the fields spent the turn's points and the next turn overwrote
   them (a real loss). The original spends `+0x110` in the next turn's
   step after the orders, so they count. New `Empire::research_carry`:
   what the diplomacy step added joins the next turn's points.
3. **Last turn's war score** (`+0x40`): `Side::last_war_score`, loaded
   from saves (`field_38[1]`). Nothing found reads it.
4. **War counters, slots 308 and 309** (`0x67d2b0`, from `0x5b2420`):
   `Diplomacy::counters` (wars, embargoed, sanctioned) counted by each
   relation turn in contact, cleared where slot 9 runs (after the AI
   orders, `state.rs`), loaded from saves (`field_5c8`).
   `foreign_ai::View::wars` reads `Diplomacy::wars` instead of recounting.
5. **`PendingMessages`** (`0x5be770`, `0x5b3a20`): once per empire per turn
   when it read a pronouncement other than kinds 9, 10, 14 (gifts count).
6. **Senate leader ties by power rank** (`0x5c2610`, `0x6b9cf0`,
   `0x6ba1b0`): `senate::World::ranks` is the last snapshot's places once
   one exists (`Events::history` not empty); `find_leaders` follows the
   original's branches, rolls included.
7. **A passed bill's `Start Sitrep`** (`0x5c4240`): the data's column 6
   (`ProposalRules::start_sitrep`, `LawRules::start_sitrep`) posted to every
   seated empire with `Value::Bill`, after the bill takes effect. The
   proposals' names have no `ReportType` row, so they never show: kept,
   `original-bugs.md` row 94.

Write-ups updated: `diplomacy.md` (the turn, `0x5b34a0`, pass 48, pass 49,
the AI's wars), `senate.md` (bills, leaders, not ported). Unit tests for
each gap in `diplomacy.rs`, `senate.rs`, `moo3-data` `rules/senate.rs`, and
`tests/systems.rs` (`diplomacy_research_points_reach_the_next_turns_research`).

### Left open, leads for later

- A law's `End Sitrep` (`LWnnESIT`, has `ReportType` rows): probably posted
  by each law's turn (`0x5c4210`, from `0x5c2a00`); not traced. No row
  covers it yet.
- U-10's "holy war side `+0x30` == 3" in the war-loss step (`0x5b3a20`):
  the port already keeps that byte as `Side::border_policy`, so the
  exception (negate the casus belli change when it is 3 even at war) looks
  portable now; it was out of scope here.
- Research timing: the port spends a turn's points in its ageing, the
  original in the next turn's step after the orders (with that turn's
  sliders). Unchanged here; only the carry was added.
- A game loaded from an original save starts with no carry (the save's
  `+0x110` already holds last turn's diplomacy points, mixed in).

### Gotchas

- Ghidra's project was locked by another thread part of the time; the
  decompiles used are in `MOO3_RE/out/d99_annot.c` and older files there
  (`dip5`, `dip7`, `msg3`, `sen`, `due8_direct`).
- `moo3-sim/tests/original.rs` fails 6 of 13 with `MOO3_INSTALL_DIR` set,
  because the install's `AutoSaveHistory` was overwritten (known). See the
  PR for the run against main.

## Part 5: row 9.8, unrest and revolts (2026-12-21)

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The previous handoff (the RE
audit that wrote plan section 9, PR #468, and the Shipyards SHIP DESIGN and
FLEETS tabs, 8.7, PR #469) is `git show 41ca1e9:handoff.md`; read it for
the section 9 row list and the audit's working files.

### What this thread did

Plan row 9.8 (plan `docs/plans/9.8-unrest-revolts.md`), from the audit cthis
asked for. Branch `claude/project-thread-qgkamb`, one PR to main, not merged.
No player build.

- **The revolt** (`0x6be950`, the tail of region slot 3): a peopled region in
  revolt rolls two `[1, 51)` dice on the galaxy stream and calls region slot
  64 (`0x6c0620`), the bombardment's collateral damage, with class 2, that
  strength and empire -1 (no attack event). Planet slot 359 (`0x699630`)
  sums the counts and posts `RevoltDestroyBuildings` (planet, count) to the
  local player. Ported as `government::revolt`, run from `homeworld::produce`
  after each region's unrest update; the report goes to the owner
  (`reports::kind::REVOLT_DESTROY_BUILDINGS`).
- **The viceroy's kept order** (`0x6436d0`): a person's order 4 leaves a
  record on the empire's AI (`tAICommerce`, 10 turns, weight `2 x (ruler
  ability + 5)`, -2 a turn). While one exists the viceroy's step is
  `min(10, max(0, 10 - ceil(weight)))` and the rate stays within it of the
  kept rate. Ported as `Empire::kept_taxes` (`government::KeptTax`, hashed
  only when not empty), kept in `SetPlanetTax`, aged at the start of
  `apply_orders`, read by `government::kept_step`.
- **Unrest re-measured** (new ignored probe `autosave_compare::planet_unrest`,
  on `C:\Users\c_thi\MOO3_RE\savegames_backup\AutoSaveHistory`): 48 of 52 on
  main, 50 of 52 now; every tax rate exact; `compare_one_turn` region unrest
  31 to 33 of 36, all else unchanged. The fix: an area finished this turn
  has no staffing (area `+0x28`, stored by slot 33 before the build queue),
  so a new government area calms nothing until next turn. `homeworld::produce`
  diffs the areas around `spend_budgets` and `gov_areas::Staffing` gives
  those 0 (government, military, recreation and the sharing counts).
- Write-ups: `government-unrest-research.md` ("The revolt", the re-measure
  under "Military and recreation areas", "The viceroy"). Plan row 9.8 Done.
  No new original bug.

### Tests

- New: `planet_buildings::tests::a_revolt_wrecks_its_region`,
  `government::tests::a_kept_tax_order_holds_the_viceroy_back`,
  `systems::real_new_government_areas_calm_from_the_next_turn` (fails
  without the fix); `systems::real_viceroy_switch` now checks the kept order.
- `driver.sh check` with `MOO3_INSTALL_DIR`: see the PR. The six
  `tests/original.rs` failures (saved_task_forces_keep_their_heading,
  saved_spaceports_follow_the_rules, saved_events_rates_and_labourers_carry_on,
  saved_migration_targets_follow_the_governors,
  saved_natives_come_in_and_grow_as_saved,
  saved_colonies_grow_on_the_turn_they_land) fail the same on main: the
  install's AutoSave_00196/197 were overwritten (known).

### Left open

- The last two unrest differences are random event dice (event rows 26 and
  40 striking other planets): row 7.4.
- Where `tAICommerce` slot 15 (`0x61b3e0`, the records' ageing) is called
  was not found; the port ages at the start of each turn's orders, which the
  saves cannot tell apart.
- The original posts the revolt report only for the local player; the port
  posts it to every owner and the client shows its own.
- Ghidra: the main project was locked by another thread, so this thread used
  a copy at `C:\Users\c_thi\MOO3_RE\w98` (`run_script.ps1 -Work`); it can go.

### Next

Plan section 5 "Next up", item 6: the next section 9 row (9.9, 9.5 or
9.10), one row per thread.
