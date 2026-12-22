# Plan: war losses in a holy war (re-audit U-10, item 1)

Goal: find what sets a diplomacy side's `+0x30` to 3, the value with which
war losses lower the casus belli instead of raising it, and port the rule
if it is found. The other items of U-10 are out of scope.

1. Trace every read and write of the side's `+0x30` in the exe (Ghidra
   `Xrefs`, `FieldRefs` over `0x5b0000` to `0x5bf800`, `Decomp`).
2. Trace who gives the setter a 3, and when.
3. If found: a failing unit test, then the rule in `war_losses`
   (`crates/moo3-sim/src/diplomacy.rs`).
4. Check that computer empires reach the state in a game on the install's
   rules, and that a game still replays to the same hashes (`--verify`).
5. Correct the notes (diplomacy.md, ai.md, combat-and-columns.md, the
   U-10 row), rewrite `handoff.md`, open a PR.
