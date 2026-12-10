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
  moo3-headless/  Command-line runner that plays the simulation with no
                  graphics. Used for tests, soak runs and debugging.
```

Dependencies only point downward: `headless -> sim -> core`.

### Graphics

No graphics or windowing library has been chosen yet, on purpose. That
decision is deferred until a frontend is actually needed. When it is, it
will go in a new crate (for example `crates/moo3-client`) that depends on
`moo3-sim`. Nothing in `moo3-core` or `moo3-sim` may depend on a rendering
library.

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

## Ground rules

- No `unsafe` code (enforced by `[workspace.lints]`).
- Simulation code must stay deterministic: use `moo3_core::GameRng`, never
  OS randomness or wall-clock time.
- Entities refer to each other by id (`StarId`, `EmpireId`, ...), not by
  reference.
