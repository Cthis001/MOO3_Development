# Plan: how often planets get FLUs (row 7.4)

QA (2026-12-28, build 6c954e47) played two saves a turn in both games. From
turn 6 the original's homeworld took "1 Organic FLU" in two of its areas and
the port's in none; from turn 38 the original's ledger showed 20 AU of
Economic FLU Production and the port's 0. On the KLACKON turn 200 save it was
140 against 120. Everything is equal on load.

1. Read the rule in the original's code again: when the roll is made, its
   odds, what it depends on, how long an FLU lasts. Set it beside
   `crates/moo3-sim/src/labour.rs`.
2. From QA's two saves, count how often the port's dice give what QA saw in
   each game.
3. Compare rates over the original's own saves: every pair a turn apart, and
   the saves played in the original many times with other dice. The port plays
   each first save with many dice; the original's count is set against their
   mean and spread, for labourers gained, lost, held by areas and held by
   empires, with and without FLU generators.
4. If a rate differs: trace it, a failing test, the fix, a new protocol number
   with the old rule kept for older saves, the parity floors. If not: write it
   down and change no rule.
5. Notes, plan row, handoff, PR, merge on green Windows and Linux.

## Outcome (2026-12-28): the same rule, no change

**The rule in the code** (`0x683560`, `0x6838d0`, read again) is the port's.
Each turn, before the planets' own turns, a planet with more than 4 people
gives labourers when a roll in `[0, 100)` is below its people (each region's
people truncated, then added). It then gives 0, 1 or 2, each as likely, of a
random kind. They go to an area with room on any of the empire's planets, or
one time in three, when the handing out comes to that kind, to the empire
(20 AU a turn, the ledger's line). One that finds no place is lost. Each is
lost later with 3.25% plus 0.75% for each level of slave oppression a turn.
FLU generators give 9 a turn on top.

**The original keeps its own count.** Each empire's accounts in a save hold
how many planets gave that turn (`+0xd0`), how many labourers they gave
(`+0x50`) and how many generators did (`+0xc8`). So the odds can be checked
without the port's dice (`flus_the_original_counted`), over 1,275 empire turns
of seven sets of saves:

| | Planets above 4 people | Gave in the original | By the port's odds | Labourers |
|---|---|---|---|---|
| The person | 688 | 101 | 119.9 (2.0 sd more) | 89 |
| Computers | 5,989 | 1,068 | 1,098.5 (1.1 sd more) | 1,074 |

Of the turns in which one planet gave, 83 gave none, 83 one and 71 two. All
250 generators gave in both.

**Where they end up.** `flus_in_saves` plays each save with the port's dice.
In the long game (69 turns) areas gained 1,482 in the original and 1,496 in
the port, and the empires' own lists held 3,034 against 3,032. Only the
person's own planets differ by more than 2 sd: 17 gained against 36. The count
above says why: that person's planets gave 19 labourers where the odds give
about 38, so the dice were low, and what they gave found places as in the port.

So where there is a gap at all, the original gives slightly **fewer** than the
port, not more, and it is within chance.

**QA's figures are rare rolls, but both games can make them.** 2,000 dice of
the port from each save:

| Save | In the original | How often the port gives it |
|---|---|---|
| Turn 6 | two areas took one | two labourers in areas 1.4%; one or more 3.3% |
| Turn 38 | Economic FLU Production 20 | 2.1% |
| KLACKON turn 200 (200 dice) | 140 | 140 in 44%, 120 in 27%; from 80 to 220 |

The homeworld has 6 people that count on turn 6, so about 6 turns in 100 give
anything at all to hand out, and a third of those give none. A save of the
original holds its dice, so playing it again without other orders gives the
same labourers: that is one sample, however often it is repeated.

To repeat: `crates/moo3-sim/tests/flu_rates.rs` (four measuring tools, ignored
by default).
