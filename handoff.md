# Handoff: two parallel threads, 2026-12-21

Two threads ran in parallel; both notes are kept. Part 1: plan row 9.9, Diplomacy and Senate rule gaps (PR #472). Part 2: plan row 9.1, out-of-date notes (PR #471).

## Part 1: plan row 9.9, diplomacy and Senate rule gaps (2026-12-21)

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
   in 100: kept, `original-bugs.md` row 93. Also ported, because the gap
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
   `original-bugs.md` row 92.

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
