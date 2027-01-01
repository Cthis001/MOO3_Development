# Handoff: the classifications on a loaded save (row 7.14), 2027-01-01

## What this thread did

[Plan and figures](../../plans/planet-classifications.md). No network protocol: nothing a turn does has changed.

* **The planet screen's classifications go by the value the last turn left** (planet `+0x168`), as the original's do, not
  by one worked out as the screen asks. On the original's save of turn 217 that put 4 of 14 planets on the wrong
  side of the limit of 250 between Frontier and Secondary (Achird I, IV and VI, Bleoberis III). All 14 are right now.
* **Only the screen was wrong.** The classes a planet keeps were right already: 457 of 458 as in the original's next save.
  Turns come out the same before and after, by today's rules and by older ones.

## Left, as leads

* **Other readers of the kept value, not checked.** The original reads it (planet slot `0x45c`) at about 20 places, among them the capital
  check (`0x61dfd0`), the military AI (`0x628d52` to `0x629446`) and exchanges (`0x5b972c` to `0x5b9af3`). The port works it out
  anew in `capital.rs`, `military_ai.rs`, `exchange.rs`, `ground.rs`, `breakaway.rs` and `destroy.rs`. Where people grew or moved in
  between, the two differ by a few points. Those are turn rules: a change there needs a network protocol.
* The one planet of 458 whose kept classes differ a turn later was not looked at.
* What [the thread on planet values](../planet-value-areas/handoff.md) and those before it list under "Left" stands.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* **Ask whether the original keeps a figure before working it out for a screen.** The rings (PR 800) had the same fault.
  Comparing a loaded save with no turn played shows it at once.
