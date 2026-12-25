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

## Outcome (2026-12-25)

**Areas and buildings: the port was right.**

* **Saves.** In about 30 runs of the KLACKON game (turns 200 to 209) every planet
  that lost its last people had been struck that same turn, and all ended with no
  area but spaceports, no building and no built place. So did struck planets that
  lived: star 9 planet 3 went from 16 areas and 14 buildings to none with 3.2
  units of people left, star 134 planet 2 from 5 areas to none with 6.8. The bytes
  themselves say so; it is not how the port reads a planet with no owner.
* **Code.** Nothing `0x69c8b0` or `0x6a2c40` calls takes an area or a building but
  the seats (`0x6a2eb0`). The rolls of `0x6c0620` mark them destroyed, and the
  planet's turn takes them away (`0x6a5760`, region slot 65, `0x6c12c0`), each
  area with its place (`0x6adde0`), before the ownership check runs.
* **Port.** From the same saves with 5 seeds, all 11 deaths ended as bare. 23 of 27
  planets struck in both and still alive had as many areas left; the other 4 were
  one apart. Which planets are attacked is chance.

**Two gaps in `0x6a2c40`, now ported** (row 9.99):

* It deletes every ship on the planet's own list (`+0x194`), its orbitals. The saves
  agree: Devin was given star 21 planets 4 and 0 with 6 and 2 orbitals, untouched
  by any battle, and next turn neither list held a ship. The port left them
  with the old owner.
* It empties the queues for a conquest too. The port's ground battle left the old
  owner's queues to the conqueror, ship designs by the old owner's numbers.
