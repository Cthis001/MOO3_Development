# Handoff: three U-10 threads, 2026-12-22

Three threads merged close together; all notes are kept. Part 1: war losses
in a holy war (item 1, PR #476). Part 2: intelligence and open-border
agreements (item 5, PR #477). Part 3: the star sets (item 3, PR #478).

## Part 1: war losses in a holy war (re-audit U-10, item 1), 2026-12-21

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md) (row 9.9's follow-up). The
previous handoff (five parallel threads: 9.5, 9.1, 8.2, 9.9, 9.8) is
`git show a8edde1:handoff.md`; its "for cthis or the next thread" lists
still stand.

### What this thread did

Plan: [`docs/plans/u10-holy-war-losses.md`](docs/plans/u10-holy-war-losses.md).

- **Found.** A diplomacy side's `+0x30` is its border policy, and 3 is
  the one `MilitaryAI.txt` calls `Holy War`. Only the military AI's
  border policy step (`0x6378f0`, through `0x637ce0`, order 32 and
  `0x5be0b0`) sets it: a computer empire at war, already at total war (2),
  with a casus belli band of 8 or lower may draw "raise". A person's
  empire never gets there.
- **Ported.** The port's military AI already reached 3; `war_losses`
  (`crates/moo3-sim/src/diplomacy.rs`) now lowers the casus belli instead
  of raising it when the victim's policy is `HOLY_WAR_FRONT`. So a holy
  war feeds itself, where losses in an ordinary war push towards peace.
- **Checked against the original's saves** (long game, turns 30 to 100):
  315 of the 450 sides at war are at 3, and their casus belli falls after
  heavy losses where a side at total war's rises. Figures in diplomacy.md,
  "A holy war".
- The comment in `battle_missions.rs` that policy 3 is never set was
  wrong and is gone.

Games with computer empires at war play out differently from before (new
state hashes). Port saves are replays, so a game saved by an older build
stops loading at the first turn whose hash differs.

### Checks

- `cargo clippy --workspace --all-targets -- -D warnings` and
  `cargo fmt --check` are clean.
- `cargo test -p moo3-sim` with the install: all pass except six tests in
  `tests/original.rs` that load saves. **They fail the same way, with the
  same values, on main** (`a8edde1`): they read the install's newest
  autosaves, now turn 196 and 197 of a long game, which they were not
  written for (see below).
- With the install's rules, galaxy E for 150 turns with `--verify` and
  galaxy D for 120 turns on 4 machines finished in step.

### For cthis or the next thread

- PR #475 rewrites the whole U-10 row in
  `docs/parity/re-audit-unresolvable.md`, so this PR leaves that file
  alone. Once both are merged, mark item 1 there as resolved.
- U-10's other items: the star sets are done (part 3), what agreements 27
  and 28 exchange too (part 2); the two
  `0x6c0xxx` loss callers and slot 329 wait for the general search.
- The six failing save tests are new information about late games
  (`saved_task_forces_keep_their_heading`, `saved_spaceports_follow_the_rules`,
  `saved_events_rates_and_labourers_carry_on`,
  `saved_colonies_grow_on_the_turn_they_land`,
  `saved_migration_targets_follow_the_governors`,
  `saved_natives_come_in_and_grow_as_saved`). Not looked into; they fit
  plan row 7.4. CI does not see them (no install there).
- Ghidra allows one user of the shared project at a time. When another
  thread holds the lock, copy `MOO3_RE\ghidra` to a scratch folder and run
  there; several `-postScript` in one launch save the start-up time.

## Part 2: intelligence and open-border agreements (plan 9.44), 2026-12-22

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The previous handoff (five
parallel threads: 9.5, 9.1, 8.2, 9.9, 9.8) is `git show a8edde1:handoff.md`;
its open points still stand.

### What this thread did

Item 5 of U-10 only, following
[`docs/plans/9.44-intelligence-open-border.md`](docs/plans/9.44-intelligence-open-border.md).
Branch `claude/project-thread-woyf38`, PR #477, not merged (merging needs
cthis's yes). No player build.

1. **Intelligence (27)** shares exploration: each turn every star one of the
   two has explored is explored for the other, with no report (`0x5ca6f0`,
   `0x403f80`). It draws no dice and its value never moves. Ported:
   `diplomacy::ongoing`, `Diplomacy::sharing`, `Fog::share`.
2. **Open border (28)** is only a 1.3 trade multiplier. Agreements run in
   the order made, so it raises only an economic agreement made after it,
   and the computer never makes them that way round. It gives no passage.
   The port already did this; a test pins it (`original-bugs.md` 98).
3. **The trade multiplier is back at 1 before the orders** (`0x5bebf0`), so
   sanctions, embargoes and open borders never reach the planets' port
   trade. The port let last turn's through. Ported:
   `Diplomacy::reset_trade` (`original-bugs.md` 99).

Write-ups: `diplomacy.md` ("What intelligence and open borders do"),
`economy-turn.md` ("Trade").

### For the next thread

- **U-10's row** in `docs/parity/re-audit-unresolvable.md` is not edited
  here, because PR 475 (open) changes the same line. Once both are merged,
  take item 5 out of that row and point it at plan 9.44.
- Bug rows 98 and 99 sit above row 95 so that this PR and PR 475 (rows 96
  and 97) merge without a conflict; put them in order once both are in.
- The other U-10 items are untouched.

### Gotchas

- The main Ghidra project was locked by another thread; the copy at
  `C:\Users\c_thi\MOO3_RE\w98` was used (`run_script.ps1 -Work`), so keep
  it for now. This thread's output is in `C:\Users\c_thi\MOO3_RE\u10_5`:
  `d1_annot.c`, `d2.c`, and the scans `scan.py`, `scan2.py`, `callers.py`
  (direct callers of an address, in seconds).

## Part 3: the star sets trade agreements count (U-10, item 3), 2026-12-21

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in one place,
[`docs/project-plan.md`](docs/project-plan.md) (noted in row 9.9). The
previous handoff (five parallel threads: 9.5, 9.1, 8.2, 9.9, 9.8) is
`git show a8edde1:handoff.md`; its open items still stand.

### What this thread did

One PR from branch `claude/project-thread-5wzs0r`, not merged (merging needs
cthis's yes). No player build. Plan:
[`docs/plans/trade-star-sets.md`](docs/plans/trade-star-sets.md). Ghidra
output is in `C:\Users\c_thi\MOO3_RE\out\u10_*`.

* **`+0x35c` is the systems an empire shares**: a star goes in, for both
  empires, when one gets its first planet where the other has planets, and
  never comes out. A new empire's capital does not count.
* **`+0x39c` is the stars one lane or wormhole away where another empire has
  planets**, worked out afresh in every turn's ageing.
* A trade agreement's size now adds `ShareSystem` for each shared system of
  the receiver's where the sender has a system (to 2) and `OneJumpAway` for
  each near star (to 4). New file `crates/moo3-sim/src/trade_stars.rs`; both
  sets are read from original saves and are in the state hash.
* **Against the original's saves:** 121 of 121 proposed agreements have the
  save's size (104 without the sets). Run `trade_sizes` in
  `crates/moo3-sim/tests/autosave_compare.rs`.
* The write-up is in `docs/reverse-engineering/diplomacy.md`, pass 48, "The
  star sets". `ai.md` said nothing fills `+0x35c` and `+0x38c`; both are
  filled, and it now says so.

Port saves are replays, so a game saved by an older build stops loading at
the first turn whose hash differs, as after any rule change.

### Found on the way, not done

1. **Computer players' choice of enemy leaves out the shared systems.** In
   `0x630d20` a candidate empire with a star in `+0x35c` weighs three times
   as much (one in `+0x38c`, 1.5 times), and those stars come first when the
   target star is picked. `+0x35c` is now `Empire::shared_stars`; `+0x38c` is
   added to by star slot 50 (`0x6d6e50`) and needs tracing first.
2. **Meeting other empires leaves out wormholes.** `diplomacy::mark_seen`
   follows star lanes only, but the original's pass (`0x6db9c0`) also follows
   wormholes, so empires joined by one may meet late. `border` in
   `capital.rs` already counts them.
3. **U-10's row in `docs/parity/re-audit-unresolvable.md` still lists the
   star sets.** It was left alone because PR #475 rewrites that row; take
   them out once that is merged. The rest of U-10 stays open.

### Next

Section 5 of the plan ("Next up") is unchanged: section 9's rows, 9.10 next.
