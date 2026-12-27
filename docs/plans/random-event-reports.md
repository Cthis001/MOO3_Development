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

## Which events come

QA then read the SitReps of turns 51 to 106 of one port game (build cf23ce6): 8 event lines, 7 of them
on the whole empire. Is the port's mix the original's?

**The code.** `strike`, `good_luck` and `pick` were read again next to `0x6baba0`, `0x6bb140`
and `0x6bb0a0`: the same rolls in the same order. An event that is drawn but has nothing to act on is not
drawn again. `LeaderKilled` never finds a leader, a research event may find no project, and a planet
event no planet; these tell nothing, in both.

**What the table gives.** By the balls of `RandomEvents.txt`, without the first row, which never comes:

| Luck | Balls | Modifiers on the empire | On a planet | Research | Collateral | Leader |
|---|---|---|---|---|---|---|
| Good | 513 | 350 | 129 | 34 | | |
| Bad | 1113 | 518 | 442 | 102 | 26 | 25 |

**Counts**, each against what the code gives for the places the struck empires had:

| | Events | Good | Empire, good / bad | Planet, good / bad | Research, good / bad |
|---|---|---|---|---|---|
| The original's saves | 89 | 50 (45.4) | 35 (31.0) / 15 (20.3) | 10 (11.4) / 18 (17.3) | 5 (3.0) / 3 (4.0) |
| The port's pick alone, 400,000 turns of 12 empires | 479,418 | 239,651 (239,686) | 163,464 (163,529) / 111,418 (111,573) | 60,292 (60,272) / 95,332 (95,204) | 15,895 (15,886) / 22,153 (21,970) |
| 44 port games, turns 50 to 106 | 2,550 | 1,335 (1,294) | 886 (883) / 583 (584) | 354 (326) / 469 (499) | 95 (86) / 90 (115) |

New events came 0.101 times a turn for each empire in the games.

**What is told.** In those 44 games empires were told 2,384 lines, 64% of them on the whole empire
(modifiers or research). 82 of 440 empires had 8 lines or more in the 56 turns, and of those 9 had at
least 7 in 8 on the whole empire.

**QA's eight lines** were all good luck, as a weaker empire mostly gets. Of good luck's lines 75% act on
the whole empire, and 86% read so: `SysEntStar` is two rows with one text ("all over the
empire"), and the one with 56 of their 73 balls acts on one planet. Seven or eight in eight then
comes about 68% of the time. Nothing to change.
