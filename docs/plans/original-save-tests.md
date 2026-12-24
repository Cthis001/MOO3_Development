# The original-save tests that fail

Source: the handoffs of PR 516 and PR 512. `crates/moo3-sim/tests/original.rs` needs the
install and its saves, which CI does not have, so failures there go unseen. On main, 5 tests
fail with only the turn-200 KLACKON save, and 9 with the KLACKON autosaves of turns 196 to 198.

## Steps

1. On cthis's PC: list every failing test with its message, for each set of saves (the install's
   own folder, the turn-200 save alone, turns 196 to 198, the long game). Read only; the saves
   are copied out of the install before use, as a new game overwrites its autosaves.
2. For each failure, decide which is wrong:
   * the test assumes something only true early in a game, of one kind of save, or of another
     game's saves: narrow the test to what the original does, with the reason, never just loosen it;
   * the port differs from the save or the exe: find the cause (compare the save's figures, then
     the function in the exe) and fix the port.
3. A test that runs without the install for each fix in the port.
4. Run the save tests again on every set. No set that passed may fail.
5. Whole suite in the cloud and in CI, notes in `docs/reverse-engineering`, `handoff.md`, PR,
   merge once Windows and Linux pass.
6. Remove the build folder made on the PC.
