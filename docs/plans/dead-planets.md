# Plan: what a planet keeps when its people die out

The handoff of row 9.96 noted that Tania's 2nd to 4th planets have no areas,
area buildings or places left in the original's first save after they die out,
while `GameState::lose` clears none of these.

1. Read the save bytes themselves (not the port's reading of them) of every set of
   consecutive saves at hand: planets that died, and planets struck that did not.
2. Read `0x69c8b0`, `0x6a2c40` and region slot 65 (`0x6c12c0`) in the program: does
   losing the planet, or anything after it, take areas and buildings away?
3. Play the same turns in the port from the same saves with several seeds
   (`crates/moo3-sim/tests/dead_planets.rs`) and set what stands against the saves.
4. Only if the port keeps what the original does not: a failing test, the rule, the
   old rule in `PastRules`, the next `PROTOCOL` and its kept save.
5. The tests on real saves on cthis's PC, the notes, the handoff, merge on green.
