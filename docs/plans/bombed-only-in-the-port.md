# A planet bombed only in the port (row 7.4)

In game `h3_5` the port bombed orbit 2 of star 24 (Tome) on 31 of 51 single turns, the
original on none ([late empire figures](late-empire-figures.md)). That alone put empire 3
2% short of people and 6% short of farms.

## Plan of execution

1. Who sits at the star, their stance and treaties, whether a battle is called off, and
   what the original does there, from its saves.
2. Trace the cause: the original's code, then its orders in the running game.
3. If it is a rule, correct it as protocol 140 with the old rule kept for older saves, and
   count how often it matters in the other late games. If not, write down why.
4. Measure again; plan row, hand-off, pull request.

## Outcome, 2026-12-31: a fault of the measurement, no rule changed

**Who.** From turn 207 both planets are empire 3's, with 36 of its ships and 7 of its ally's
overhead. The bomber in the port is empire 1, the player's own, at war with empire 3. Each
turn the port sent about 80 to 140 of its reserve ships there and won.

**In the original that empire sends nothing.** Its reserve grows from 169 ships on turn 150
to 1,312 on turn 250 while its task forces shrink from 21 ships to 14. In the seven
other late games looked at the player's task forces never grow either.

**Why.** Those games were loaded from saves and played on with auto-run switched on by hand:
our script wrote "computer" over the player's type in memory. Every order of the original was
recorded from turn 216 to 220 of this game. On the first turn the type is the computer's for
the last order alone. From turn 217 on it is a person's again, and the empire gets only what
the advisers of a person order (kinds 4, 6, 19, 20, 59 to 62, 93, 94) and now and then 31
or 32, never a task force
(46, 47, 55, 64, 73). What sets the type back was not traced; it is not order 100, which ends
a real auto-run. A game begun under auto-run keeps the type to the auto-run turn
([ui-layouts.md](../reverse-engineering/ui-layouts.md), "Auto-run's turns").

`empire_compare` handed that empire to the port's computer. With `MOO3_IDLE=1` it is a
person's who gives no orders, as in the original. Turns 200 to 250, three dice each:

| After one turn | as a computer's | as a person's |
|---|---|---|
| Empire 3 of `h3_5`: people, farms | -2.05%, -5.73% | +0.06%, +0.03% |
| Empire 9 of `p5_3`: people, government areas | -1.42%, -4.64% | -0.03%, -0.44% |
| Empire 1 (the player) of `p5_3`: people | +2.04% | -0.22% |
| All computers: people | -0.058% (z -6.0) | within chance |
| All computers: taxes collected | -0.066% (z -4.9) | -0.032% (z -2.6) |
| All computers: infrastructure | -0.102% (z -11.2) | -0.087% (z -9.8) |
| The player: treasury | -15.6% (z -12.2) | -0.07% (z -2.7) |

**How often it matters.** One set of dice, 13 games with all 51 turns: the player's empire
bombards somewhere on 71 turns as a computer's (29 in `h3_5`, 35 in `p5_3`, 7 in `g3_6`) and
on 3 as a person's, all in `g3_6`. The other ten games have none either way.

The run as a person's lost one save's figures of 667 to a shortage of memory.

**Earlier results.** They compare the computers, and the rules found with them were read in
the original's code, so they stand. The parity floors (`floors_late`) already load the player
as a person. The player's smaller research budget
([late research points](late-research-points.md)) was this fault.
