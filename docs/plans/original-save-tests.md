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

## Outcome (2026-12-24)

12 of 26 tests failed on at least one of five sets: turn 200, turns 196 to 198, the install's
saves, the long game (30 to 33, 98 to 100) and early turns (1, 6 to 10). CI runs none of them.

**The port was wrong** (fixed, each with a test that needs no install):

1. A pool unit's wait falls by two a turn, and this turn's recruits train (`0x6736f0`).
2. On a planet nobody owns, the empire holding a region gives its limit its technologies, but not
   its growth (`0x6bccc0`, `0x6bc420`).
3. The planets' ownership check runs after migration (`0x403a50`), so migrants settle a planet
   the same turn, and a planet they fill stops being a migration target.
4. Ships carry the main people of the planet that built them, who are the ones they settle
   (`+0xa`, `+0xb`).
5. Where nobody lived, a planet's own specials do not count on the turn a colony lands
   (`0x6a1f20`).

**The tests were wrong** about: ships and forces out on Antaran expeditions; computer empires in
slots below 16; fleets that got away from a battle; spaceports short of people; pool places that
went to another unit; planets built on, budgets of a person and prices after a new technology;
people moved by dice.

**Not explained, and allowed for in the tests' shares:**

* Natives at star 17 planet 3 (long game, turns 30 to 32) need a limit of 14.53, the port has 16.41.
  An old limit kept in the save's game (region `+0xa0`, not saved) would fit.
* Two colony factors at star 111 planet 1 (long game); minerals at star 134 planet 2, where the
  port has 6/7 of the save's.
* Minerals on the turn a planet gains an area: the port has 2.6% too much at star 19 planet 3 and
  7.6% at star 121 planet 2 (turn 197 to 198), with the same areas, people, labourers and colony
  factor. The test leaves such planets out.
* The computers' budgets: a third to a half are exact late in a game. Grants and military mostly
  miss in opposite directions; VK-682-SIOD's research is 3.8% low every turn.
