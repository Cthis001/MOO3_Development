---
name: run-moo3
description: Build, run, test, soak and screenshot the MOO3 Rust rewrite, and find and fix where the port differs from the original game by comparing one played turn against the original's autosaves (measure, isolate, trace, fix, re-measure). Use to run the game headless, take a client screenshot, check a change before merge, or work a "match X to the autosaves" plan pass.
---

# Run MOO3 and close gaps against the original

The rewrite is a Cargo workspace: `moo3-sim` (the turn), `moo3-data` (the
original's files and saves), `moo3-headless` (a game with no window),
`moo3-client` (wgpu window, `--screenshot` renders offscreen), `moo3-net`.
Everything goes through `.claude/skills/run-moo3/driver.sh`. Paths are
relative to the repository root.

## Prerequisites (cloud container, Ubuntu)

```bash
.claude/skills/run-moo3/driver.sh setup   # libasound2-dev pkg-config mesa-vulkan-drivers libvulkan1
.claude/skills/run-moo3/driver.sh build   # ~2 min cold, release, whole workspace
```

With `libasound2-dev` the client builds here too; `--exclude moo3-client`
is no longer needed.

## Run (agent path)

```bash
.claude/skills/run-moo3/driver.sh screenshot          # /tmp/moo3-shots/map.png, 1280x800 star map
.claude/skills/run-moo3/driver.sh hash 7 50           # "finished at turn 50 | state hash ..."
.claude/skills/run-moo3/driver.sh soak 400            # 400-turn game, --verify 300, 4 machines 300
.claude/skills/run-moo3/driver.sh check               # fmt, clippy -D warnings, all tests (CI's gate)
```

Look at the PNG with Read. Without the original install the game has no
rules: empires show `treasury 0`, so headless here proves determinism and
no panics, not fidelity.

## The gap loop (how plan passes find and fix errors)

Every "Match X to the autosaves (5.9, pass N)" PR follows this loop. The
original's autosaves (`AutoSave_00006`..`10`, consecutive turns of one
game) and the install live only on cthis's PC (`C:\GOG Games\Master of
Orion 3`), so steps 1, 2 and 5 run there through Remote Control with
`MOO3_INSTALL_DIR` set. Steps 3 and 4 can run anywhere.

1. **Measure.** `MOO3_INSTALL_DIR=... driver.sh compare` loads each save,
   plays one turn with no orders, and sets each empire against the next
   save. It prints `exact matches: treasury 18 of 40 ...` and every miss as
   `port/save`. Write the counts down: they are the before.
2. **Isolate.** Pick the figure that goes wrong earliest in the turn
   (`GameState::age_galaxy` order: economy, colony landing, star turn,
   growth, unrest, revolts, migration; the AI's orders come before).
   Then cut it off from its inputs: in a scratch copy of the probe, put
   the next save's own values into the port's inputs (for example the
   save's planet spending before the finance adviser runs) and compare
   again. If the step now matches, the gap is upstream; if not, it is in
   the step. Narrow to one empire or planet and one turn, and print the
   step's intermediate values. Scratch probes stay in the scratchpad
   (the plan thread kept `tmp_tr.rs`, `tmp_econ.rs`...); anything worth
   measuring again goes into `figures` in
   `crates/moo3-sim/tests/autosave_compare.rs`.
3. **Trace the original.** Find the step's notes in
   `docs/reverse-engineering/*.md` (they name `moo3.exe` addresses such as
   `0x61e6d0`). Read the decompiled function and its callees with
   `tools/re/ghidra/DecompTree.java` on cthis's PC; output stays in
   `~/MOO3_RE`, never in the repo. Look for what the port leaves out:
   an amount never paid out, a field the import does not read from the
   save (`crates/moo3-sim/src/original.rs`), a step in the wrong order.
4. **Fix, keeping the original's bugs.** Port what the exe does, even when
   it is wrong; add such cases to `docs/original-bugs.md`. If the save
   holds the figure, import it in `original.rs` too. New state that the
   turn reads must go into the state hash; that changes the golden hashes
   (`crates/moo3-sim/tests/turns.rs`, `systems.rs`), which is expected:
   update them and say so.
5. **Re-measure.** Run `compare` again; the counts must go up (pass 169:
   items 4 -> 22 of 40, treasury 4 -> 18 of 40). Note anything that got
   worse (pass 169: biomass 44 -> 42) rather than hiding it, and name the
   next gap.
6. **Record and ship.** Add a "pass N" section to the matching
   `docs/reverse-engineering/*.md`, a test for the new rule, a line in
   `handoff.md` (counts before/after, what is left, next), the plan item
   in `docs/project-plan.md`. Then `driver.sh check` and `driver.sh soak`,
   commit as `<What changed> (5.9, pass N)`, PR, merge.

## Tests

`driver.sh check` runs everything. Install-gated tests print
`skipped: set MOO3_INSTALL_DIR ...` and pass, so a green run here says
nothing about fidelity; `driver.sh saves-tests` on cthis's PC does.

## Gotchas

- wgpu finds no adapter in the container ("no graphics adapter ... vulkan
  drivers/libraries could not be loaded") until `mesa-vulkan-drivers` is
  installed; lavapipe then renders the screenshot in software. No xvfb is
  needed for `--screenshot`.
- `--screenshot` writes BMP; the driver converts it to PNG next to it.
- The original counts turns from 1 (`AutoSave_00001` is turn 1); the port
  from 0, so a loaded save has `state.turn + 1 == save turn`.
- Empire ids: the New Orions are 0, players 1 and up; match port and save
  empires by name, and skip save slots 32 and above.
- Two saves only make a pair when they are in one folder, have the same
  stars and every empire's `government_turns` went up by exactly one.
- The probe plays the turn with no orders (`advance(&[])`); a person's
  empire in the save sent orders, so computer empires are the fair
  comparison.
- Rust 1.97's clippy (the container's `stable`, 2026-12-15) fails main on
  four `needless_range_loop` errors in `designer.rs` and `spending_ai.rs`
  that older clippy let through, so `driver.sh check` stops at clippy
  here. Fix them in their own PR, or run `cargo test --workspace -q`
  directly until then.
- Timing on cthis's PC is noisy; compare old and new executables
  alternately.

## Troubleshooting

| Symptom | Fix |
|---|---|
| `error: no graphics adapter` from the client | `apt-get install -y mesa-vulkan-drivers libvulkan1` |
| clippy: "the loop variable `i` is used to index `values`" | newer clippy on unchanged main, see Gotchas |
| `compare: set MOO3_INSTALL_DIR ...` | only cthis's PC has the install and saves; run it there |
| compare prints `skipped: no two saves of one game a turn apart` | the autosaves were overwritten by a new game; keep a copy of `AutoSave_00006`..`10` |
