# Handoff: plan row 9.9, diplomacy and Senate rule gaps (2026-12-21)

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in one place,
[`docs/project-plan.md`](docs/project-plan.md). The previous handoff (the RE
audit, PR #468, and the Shipyards tabs, PR #469) is
`git show 0fbe66c:handoff.md`.

## What this thread did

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

## Left open, leads for later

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

## Gotchas

- Ghidra's project was locked by another thread part of the time; the
  decompiles used are in `MOO3_RE/out/d99_annot.c` and older files there
  (`dip5`, `dip7`, `msg3`, `sen`, `due8_direct`).
- `moo3-sim/tests/original.rs` fails 6 of 13 with `MOO3_INSTALL_DIR` set,
  because the install's `AutoSaveHistory` was overwritten (known). See the
  PR for the run against main.
