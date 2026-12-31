# A colony the original founds on turn 221 and the port does not (row 7.4)

From the original's save of turn 221 of game `h3_3` empire 9 founds a colony at star 15,
planet 5, that turn. None of 40 dice of the port did
([late infrastructure](late-infrastructure.md)).

## Plan of execution

1. Settle whether it is chance: count colonies founded in all late single turns in both
   games, and follow each planet only the original settles through more dice.
2. If it is a rule, find it in the original's code and check it against what the original
   did in all its games.
3. Port it with the next free network protocol (142 belongs to PR 869), the old rule kept
   for older saves.
4. Measure the same planets and the late games again.
5. Tests, all kept older saves, parity check, plan row, hand-off, pull request.

## Outcome, 2026-12-31: a rule. The fastest ships leave the reserve first

**The count is even, the planets are not.** In 667 single turns of 24 games on turns 200 to
250 computer empires found 174 colonies in the original and 173.7 in the port. 159 of the
174 are founded with all three of the port's dice, but eight with none.

**What happens at the planet.** Both games send a waiting colony ship from star 23 to it. The
port's was slow and needed two turns. The original's had a better drive and landed the
same turn, on top of a third of a million people left there from a colony that had died the
turn before: more than one million in all, so the planet was its own.

**The rule.** Whenever the original forms a task force it sorts the ships of the reserve, the
fastest between stars first, then the fastest in a system (`0x5a3a90`, `0x5a42e0`). The
port took them in the order they stood in. This holds for every kind of task force: warships,
scouts, colony and outpost ships. Transports are taken from the end of the list, so the
slowest go. The port already sorted that way on the SHIP TASK FORCE screen, but not where
computer empires and orders form task forces.

**Checked against the original's games.** On 503 turns an empire sent some, not all, of its waiting
colony ships and had them of more than one design:

| Which ones the original sent | Turns |
|---|---|
| the fastest, where the speeds differ | 417 of 431 |
| the first in the reserve (the port until now) | 137 of 503 |

**After the change.** The first three of these four are founded with every one of 12 dice now, none before:

| Colony | Before | Now |
|---|---|---|
| `h3_3` turn 221, star 15 planet 5 (empire 9) | 0 | 12 of 12 |
| `h3_3` turn 216, star 32 planet 1 (empire 6) | 0 | 12 of 12 |
| `h3_3` turn 200, star 32 planet 1 (empire 6) | 0 | 12 of 12 |
| `h3_6` turn 246, star 4 planet 3 (empire 5) | 0 | 3 of 12 |

Three more of the eight were chance all along (1, 2 and 4 of 12 dice). The last, `h3_4` turn 228, is still never founded: 0.995
million people against 1.014 million in the original. That is a lead, not looked at.

Over all 667 turns (3 dice each) no colony is founded that the original lacks and the old rule did not found too (12 a die both ways).
The number of task forces is 0.45% above the original's, 0.83% before. All parity floors hold.
