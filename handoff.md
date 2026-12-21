# Handoff: computer money and policy (9.5), 2026-12-21

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in one place,
[`docs/project-plan.md`](docs/project-plan.md) (row 9.5 is Done). The
previous handoff (RE audit, plan section 9, PR #468; Shipyards 8.7, PR
#469) is `git show 0fbe66c:handoff.md`; its list of section 9 rows and the
suggested order are still the guide.

## What this thread did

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

## For cthis or the next thread

- Kept on purpose: a tribute payer's treasury loses the tribute paid over
  the whole game every turn (original-bugs 92). A game where the computer
  pays tribute for long will drain that empire; say if this should be
  fixed instead.
- Not traced: who files the requests of kinds 59 and 60 that pin budget
  bands, and when empire slot 9 (`0x672960`, which clears the tribute
  totals) runs.
- The headless games do not show whether tribute came up; the unit tests
  cover the paths.
