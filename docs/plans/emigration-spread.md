# People leaving a planet: a rule or the dice (QA, 2026-12-28)

QA saw more people leave Achird I in the port than in the original on three
turns played from the same saves (0.440 against 0.165, 0.836 against 0.539,
0.406 against 0.354). Three pairs cannot settle it.

1. The original's saves keep, for every planet, how many people left it on the
   turn just played. So every pair of saves a turn apart gives a figure for
   every planet, not one planet's three.
2. Play each earlier save one turn with many dice and set the original's
   figure in the port's spread: for Achird I, for the whole empire, and for
   every planet of every game kept.
3. Read the original's code for who leaves and how many again
   (`0x6b7270`, `0x6b73d0`, `0x6b76b0`) against `moo3_sim::migration`.
4. If the original's figures are off the spread in one direction, find the
   rule and correct it (protocol, old rule for old saves, a kept save, parity
   floors). If not, write down the numbers and change no rule.

## Found

Done 2026-12-28. QA's three turns are chance. Over every planet the port sent
about 2.4 percent too few, because its walk between stars left out wormholes
and systems an empire holds without a planet; both are in now (protocol 74).
The figures, and the one planet still off, are in
[`migration.md`](../reverse-engineering/migration.md), "How many leave a
planet".
