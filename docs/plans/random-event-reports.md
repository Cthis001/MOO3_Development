# Random events: how often they come, and which are told (QA item 328)

QA read the SitReps of three new games side by side, 91 turns, with Random
Event Frequency Normal: 10 "Event:" reports in the original, 1 in the port.

## What was found

* The rolls are the original's (`0x6baba0`, `0x6bb140`): one in 10 a turn for
  each empire. That is what QA counted in the original (10 in 91 turns).
* The port left out reports. `tEmpireModifiersEffect` has the same slot 4 as
  `tPlanetModifiersEffect` (`0x67ebc0`; the tables at `0x927f04` and
  `0x927e3c`), so an event that acts on a whole empire is told too. The port's
  notes said it told nothing.

## Steps

1. Count the events and the event reports in the original's saves, and in port
   games begun from nine of the original's new games.
2. Tell an empire of its `EvEmpMod` events, and a spy mission's target of its
   `EvEmpMod` missions, which use the same effect.
3. Put right what else the trace showed: collateral damage names the planet
   hit, a planet's event is told to who holds the planet by then, and dead
   empires are not rolled for (this changes the dice, so a new network protocol
   and an entry in `PastRules`).
4. Tests, `driver.sh parity`, the full suite, a soak, the docs.

## Counts

| | Empire turns | New events | A turn |
|---|---|---|---|
| The original, long game (71 saves in a row, one event in 10) | 815 | 80 | 0.098 |
| The port, 54 games of 40 turns, one in 10 | 21,600 | 2,204 | 0.102 |

About half of all events act on a whole empire (39 of the 80 in the original's saves). The first
player's empire in the 54 games was told of 195 events in 2,160 turns (0.090); without the
empire-wide ones, as before, 86 (0.040). QA's 91 turns should then have had about 8 in the
original and 4 in the port, so 10 and 1 were this fault and some luck. The original's own
saves hold such reports (`HfogWashing`, `ScientificGather`, `AIUprising`), with the empire's
name and its capital as their value, which no text shows.
