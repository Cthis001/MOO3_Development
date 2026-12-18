# Handoff: a local folder map and rules against repeated work (2026-12-18)

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in one place,
[`docs/project-plan.md`](docs/project-plan.md). Older handoffs:
`git show fbb33bd:handoff.md` (to 2026-12-18) and `git show b7ac61e:handoff.md`.

## What this thread did

* **`CLAUDE.local.md`** written in the root of cthis's checkout
  (`MOO3_Development`). It is gitignored (this PR adds it to `.gitignore`), so
  it is not in the repo; sessions in `.claude/worktrees/` load it from the
  parent folder. It holds:
  * the thread rules: start from current main; read the plan row and
    `gh pr list --state open` before starting and stop if it is done or taken;
    one goal per thread; status only in the plan; replace this file at the
    end; "cthis" in anything online; big outputs go to `MOO3_RE`;
  * the single sources of truth (plan, this file, `docs/reverse-engineering`,
    `docs/parity`, `tools/re`, the `run-moo3` skill);
  * what every top-level folder stores and what writes it. In short:
    `target/debug` is plain `cargo build`/`test` output (about 16 GB);
    `target/release` is the `--release` build the skill's `driver.sh build`
    makes and threads run, time and screenshot (and the Linux QA agent
    launches); `target/dist` is the `dist` profile (fat LTO, no debug info)
    that only `tools/package/package.ps1` builds for the player zip in root
    `dist/`;
  * what lives outside the folder: the GOG install, `%APPDATA%\MOO3`, the
    `C:\Users\c_thi\MOO3_RE` workspace (with which subfolders matter and which
    are scratch), `C:\Tools`, the Linux PC.
* Left alone: untracked `HERMES.md`, `prompt.txt` and `Saves/` in the
  checkout are cthis's own files (instructions for a separate QA agent on the
  Linux PC, and a notes file). Not ignored, not committed.
* Seen, not changed: 18 old worktrees in `.claude/worktrees/` and 374 local
  branches in the checkout. They can be cleaned up when cthis wants.

## Next

1. **7.8:** play from the main menu, list what stops play, fix one PR each.
2. **4.12:** the five LAN bugs in the row.
3. **7.4:** make the compare, battle and landing probes assert counts as
   floors; fix or relax `every_section_reads_exactly` for new turn-1 saves.

## Open technical leads (carried from the old log)

* Bombardment after a punishment strike is about 1.6 times the port's: read
  `0x475bd0`'s callers `0x4869b4`, `0x4b6cef` (7.4, 7.7).
* 5.10 classes, 46 of 533 misses: the original's per-star list of empires
  present (`tStar +0x130`) holds more than planet owners; trace who adds a
  `tSystemImp` (`tSector_v73`, `tEmpire_v90`, `tEmpire_v341`).
* The ruler may be rolled with the wrong ability table (`leaders.md`,
  "Open: the ruler's table").
* Nebula drawing: the light's scale (projection `+0x14`) and blend mode
  `0x84` are not traced; the galaxy background dust is not drawn at all.
* Master's notes: screens the port lacks ask for no notes yet.
* Measuring: the install's `AutoSaveHistory` was overwritten; compare with
  `MOO3_COMPARE_DIR` at `MOO3_RE/longrun` or `MOO3_RE/savegames_backup`.

## Known differences not on a plan row (review of 2026-12-14, not rechecked)

From a read-only compare of the port with the original. Most of its gaps
were closed since (5.9, 5.10, 6.9, 6.10, 4.8); these were not checked again:

* The sim's default difficulty is Hard; the menu's is the original's. Any
  path that skips the menu (headless, tests) plays Hard.
* A second colony ship in one task force fails, as the owner is set at once
  (`ships-and-task-forces.md`, "Still open").
* Ground battles stop after the rounds; what follows them (`0x5978a0`) is not
  ported, and region owners sit on a siege list as a guess (`ground.rs`).
* Power ranking leaves out school levels, ship sizes, planet shields and
  bases; random events and the AI read it (`events.rs`).
* The Antaran expedition countdown approximates the path finder (`antarans.md`).
* Host migration is a fix the original lacks but is not listed under "Fixed
  rather than kept" in `docs/original-bugs.md`.
* Options kept but unused: help speed, animation speed, cursor, graphic detail.
* Stale "not ported" module comments were seen in `diplomacy.rs`, `spies.rs`,
  `designer.rs` and in `breakaway.md`, `victory.md`, `diplomacy.md`, `new-orions.md`.

## Standing rules and lessons

* Never write the owner's name in the repo, commits or PRs; use "cthis". PR
  bodies leave out the "Requested by" line. Git history was left as is (2026-12-13).
* When a stack of branches is squash-merged, restart every branch above it
  from the new main; GitHub's "conflicts" on the old ones are squash artifacts.
* Remote branch deletes run from cthis's PC (the cloud proxy blocks them).
* CI's Clippy is newer than a local Rust 1.97, which flags `needless_range_loop`
  where CI does not; keep such loops clean anyway.
* Keep cthis's main checkout on `main`; an old branch there shows old docs.
