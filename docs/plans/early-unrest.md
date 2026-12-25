# Plan: does a new game start with unrest? (row 9.8)

QA (2026-12-25, build f45967e): a new game played 20 turns in both games
(Human, Easy, 2 Arm Galaxy Large, 8 computers) with the same turn 1 orders. The
port's homeworld was in unrest from about turn 3 and calm again by turn 20; the
original's was content on the turns QA noted. The galaxies differed.

1. New games in the port over many seeds, without the orders and with them
   (`crates/moo3-sim/tests/early_unrest.rs`).
2. The original's early saves: the figures on load, and one turn of the port
   from each against the next save.
3. The original's own save after the orders against the port's rule.
4. Fix only what is traced. The new game defaults go in a pull request of
   their own (#596).

## Result: chance, not a fault

**A new game is calm.** 24 games without orders: the person's capital is
content on every turn to 21. QA's games without orders are calm in both too.

**The orders bring the unrest, by the original's own rule.** The homeworld's
tax raised 4 points on turn 1 gives 33 to 37 points of unrest in every region,
and the viceroy leaves a person's rate alone for some turns.

| Turn | 24 games without orders: in unrest | Tax up 4 points | And military share 400 |
|---|---|---|---|
| 2 | 0 | 4 | 4 |
| 5 | 0 | 14 | 14 |
| 10 | 0 | 18 | 12 |
| 15 | 0 | 7 | 5 |
| 20 | 0 | 0 | 0 |

("In unrest": some region of the capital is not Content.)

**The original has the same unrest.** Its turn 5 save after the orders holds
33.33 in all six regions, exactly the port's rule: -26.67 and two tax entries
of 30. The port's game had 37.2, as its government (drawn at the start) was
another. At 33 a calm region has a 5.3% chance a turn to slip, so six regions
stay calm for four turns about one time in four; at 37 about one in nine. Over
97 of the original's saves (about 60,000 region turns) no change of state was one
`UnrestCheck` cannot make, and at 30 to 35 points 45 calm regions slipped
where the table expects 37 (22 for 38 at 35 to 40).

**One turn from each early save** (turns 1 to 10 of three games): tax rates and
tax unrest equal on every planet; the person's homeworld exact in unrest and
gross product each time. A few computer planets differ by up to 5 points, none
in unrest.

The unrest states cut food, minerals and research, which explains the falls QA saw;
the two homeworlds and governments differed too.

**Turns 6 to 11, played on in the original** from its turn 5 save with no more
orders. The port's viceroy rule, run from the turn 5 save's rate and kept order
with each save's unrest, gives the next save's rate to the last bit on all six
turns:

| Save | Home tax, thousandths | Kept order's weight | Unrest, most regions |
|---|---|---|---|
| 5 | 250.0 | 8 | 33.3 |
| 6 | 248.0 | 6 | 33.3 |
| 7 | 246.0 | 4 | 33.3 |
| 8 | 244.0 | 2 | 33.0 |
| 9 | 242.0 | 0 | 33.0 |
| 10 | 231.0 | -2 | 12.8 |
| 11 | 220.0 | -4 | -8.4 |

The original slipped too: one region was at Unrest Level 1 on turn 7 and calm
again on turn 8. The Level 3 of QA's port game is unlucky but ordinary: 5 of the
24 games with the tax rise had a region at Level 3 or in revolt on turn 10, 6 on
turn 11 and 7 on turn 12.

**Not seen:** the original's turns 12 to 15 of that game.

## Found on the way, not fixed here

1. Loading an original save drops the person's kept orders (tax and spending
   shares, `tAICommerce` `+0x1c`), so the viceroy moves them at once. QA's turn 5
   save holds tax 0.250 (weight 8, 6 turns left) and military 149 (weight 8, 8
   turns left); the port opens it at 0.240 and 21. Any comparison that starts
   from a save soon after such an order is off. In a record the target's top
   byte is the star and the high half of its third byte the orbit; the
   advisers age the records again on load.
2. A slider moved on the planet screen lowers others once nothing is left over.
   The port keeps those too as the person's orders; the original keeps only the
   moved one (order `+0x10` is 0 for it, 1 for the rest: `0x578ba0`,
   `0x61ce10`).
3. A slider moved and put back makes a record in the original, none in the port.
4. What the sliders leave over (category 6, 488 in QA's save) stays 0 in the
   port. No effect on the split was seen.
