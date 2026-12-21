# Handoff: plan 9.1, out-of-date notes (2026-12-21)

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The previous handoff (the RE
audit, PR #468, and Shipyards 8.7, PR #469) is `git show 0fbe66c:handoff.md`.

## What this thread did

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

## Where the audit was wrong or only half right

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

## Next

Row 9.1 is done. The other rows of section 9 are untouched by this thread.
