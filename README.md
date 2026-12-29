# MOO3_Development

A ground-up rewrite of Master of Orion 3 in Rust.

The original game was known for crashing mid-game, most likely from memory
errors. This rewrite uses Rust so that whole class of bug is ruled out at
compile time: `unsafe` code is forbidden across the workspace, and the
simulation is deterministic so any bug can be replayed from its seed.

This repository contains no original game code or assets.

## Layout

```
crates/
  moo3-core/      Shared primitives: typed ids, math, deterministic RNG.
                  No game rules, no I/O, no rendering.
  moo3-sim/       The game simulation: galaxy, empires, turn processing.
                  Headless. Exposes state for a frontend to read and takes
                  orders back; never draws anything.
  moo3-data/      Reads the original game's data from the player's own
                  install: .mob archives and the rule tables, as typed
                  Rust data. Contains no game data.
  moo3-headless/  Command-line runner that plays the simulation with no
                  graphics. Used for tests, soak runs and debugging.
  moo3-press-time/ When Windows says a mouse press was made, and letting
                  the pointer go: the one crate with `unsafe` calls.
  moo3-net/       Lockstep multiplayer over sockets, LAN discovery and
                  the internet relay (`moo3-relay`).
  moo3-client/    The game's window (wgpu + winit): reads the
                  simulation's state and sends the player's orders.
```

Dependencies only point downward: `headless, client -> sim -> data, core`.

### Original game data

The rewrite never ships the original game's files. It reads them at runtime
from an install the player owns. Point `MOO3_INSTALL_DIR` at it (or pass
`--install`):

```sh
# Windows (cmd)
set MOO3_INSTALL_DIR=C:\GOG Games\Master of Orion 3
cargo run -p moo3-headless -- --galaxy list
cargo run -p moo3-headless -- --galaxy A --turns 1000
cargo test -p moo3-data --test real_install -- --nocapture
cargo run -p moo3-data --example mob_ls -- "%MOO3_INSTALL_DIR%\GameDataSets\Classic_01\GameData\Common\Spreadsheets.mob"
```

Tests that need the real files skip themselves when the variable is unset,
so CI runs on small invented fixtures in `crates/moo3-data/tests/fixtures`.
Never commit game files or anything extracted from them.

### Graphics

The window is `moo3-client`, built on wgpu and winit
([decision](docs/decisions/graphics-library.md)). Nothing in `moo3-core`
or `moo3-sim` may depend on a rendering library. It opens on the main menu
and has the original's screens; on the map, drag to pan, scroll to zoom, `[` `]`
to turn it, `;` `'` to tilt it, Enter to set it straight, Shift+Enter to end the turn, `?` for the other keys.

```sh
cargo run -p moo3-client -- --galaxy A            # watch the computer play
cargo run -p moo3-client -- --galaxy A --play     # hold the first empire
cargo run -p moo3-client -- --galaxy A --turns 20 --screenshot map.bmp
```

The client crate needs Rust 1.87 or later (wgpu's minimum); the simulation
crates keep 1.80.

## Getting started

Install Rust from <https://rustup.rs>. The toolchain is pinned to stable in
`rust-toolchain.toml`, so rustup picks the right one automatically.

```sh
cargo build                     # build everything
cargo test                      # run all tests
cargo run -p moo3-headless -- --seed 42 --turns 1000 --stars 128
```

Before pushing, run the same checks CI does:

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## CI

GitHub Actions builds and tests on Windows, macOS and Linux for every pull
request, checks formatting and Clippy, and does a 10,000-turn headless soak
run on each platform.

## Status and plan

The game is not playable yet: the simulation, multiplayer and the screens
are built, and making a whole game playable in the client is the next goal.
Status, phases, milestones and the work breakdown are kept in one place,
[`docs/project-plan.md`](docs/project-plan.md). [`handoff.md`](handoff.md)
holds only the last thread's notes for the next one.

## Ground rules

- No `unsafe` code (enforced by `[workspace.lints]`).
- Simulation code must stay deterministic: use `moo3_core::GameRng`, never
  OS randomness or wall-clock time.
- Entities refer to each other by id (`StarId`, `EmpireId`, ...), not by
  reference.
