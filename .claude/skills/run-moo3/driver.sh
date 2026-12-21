#!/usr/bin/env bash
# Driver for the MOO3 rewrite: build, check, soak, screenshot, and the
# autosave comparison that measures how far the port is from the original.
# Run from the repository root:  .claude/skills/run-moo3/driver.sh <command>
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

cmd="${1:-help}"; shift || true
out="${MOO3_SHOTS:-/tmp/moo3-shots}"

case "$cmd" in
  setup)
    # ALSA headers for cpal (moo3-client), lavapipe so wgpu finds an adapter.
    apt-get install -y -q libasound2-dev pkg-config mesa-vulkan-drivers libvulkan1
    ;;
  build)
    cargo build --release --workspace
    # Which commit the exes are (the Linux PC's QA runs them from here).
    stamp="${CARGO_TARGET_DIR:-target}/release/BUILD_COMMIT.txt"
    {
      echo "commit $(git rev-parse HEAD)$(git diff --quiet HEAD -- || echo ' (with uncommitted changes)')"
      echo "subject $(git log -1 --format=%s)"
      echo "built $(date '+%Y-%m-%d %H:%M') (cargo build --release --workspace)"
    } > "$stamp"
    cat "$stamp"
    ;;
  check)
    # What CI runs, in its order. CI is often blocked by billing, so this
    # local run is the gate before a merge.
    cargo fmt --all --check
    RUSTFLAGS="-D warnings" cargo clippy --workspace --all-targets
    cargo test --workspace -q "$@"
    ;;
  soak)
    # Long games: nothing panics, two copies agree, four machines agree.
    # With MOO3_INSTALL_DIR the games use the install's rules (headless
    # reads them only for an original galaxy shape); without it they are
    # empty games that prove only determinism.
    turns="${1:-400}"
    big=(); small=()
    if [ -n "${MOO3_INSTALL_DIR:-}" ]; then big=(--galaxy E); small=(--galaxy D); fi
    ./target/release/moo3-headless "${big[@]}" --seed 1 --turns "$turns" | tail -1
    ./target/release/moo3-headless "${small[@]}" --seed 7 --turns 300 --verify | tail -1
    ./target/release/moo3-headless "${small[@]}" --seed 7 --turns 300 --players 4 | tail -1
    ;;
  hash)
    # Final state hash for a seed; compare before/after a change to see
    # whether it touched the simulation at all.
    ./target/release/moo3-headless --seed "${1:-7}" --turns "${2:-50}" | tail -1
    ;;
  screenshot)
    mkdir -p "$out"
    f="${1:-$out/map.bmp}"
    shift || true
    ./target/release/moo3-client --seed 7 --turns 5 --mute --no-movies --screenshot "$f" "$@"
    python3 -c "import sys; from PIL import Image; Image.open(sys.argv[1]).save(sys.argv[1][:-4] + '.png')" "$f"
    echo "wrote ${f%.bmp}.png"
    ;;
  compare)
    # The measuring tool of every "match X to the autosaves" pass. Needs
    # the original install with autosaves (cthis's PC, via Remote Control).
    if [ -z "${MOO3_INSTALL_DIR:-}" ]; then
      echo "compare: set MOO3_INSTALL_DIR to the original install (autosaves live only on cthis's PC)" >&2
      exit 2
    fi
    cargo test -p moo3-sim --release --test autosave_compare -- --ignored --nocapture "$@"
    ;;
  saves-tests)
    # The committed one-turn-against-the-next-save tests (natives, settlers,
    # migration targets) plus every other install-gated test.
    cargo test -p moo3-sim --release --test original -- --nocapture "$@"
    ;;
  *)
    sed -n '2,4p' "$0"
    echo "commands: setup build check soak [turns] hash [seed] [turns] screenshot [file.bmp] compare saves-tests"
    ;;
esac
