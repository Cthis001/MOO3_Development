# Turn rules go by the value a planet's last turn left (rows 7.4, 7.14)

The original works a planet's value out once a turn and keeps it (planet `+0x168`). [PR 897](planet-classifications.md) found that
the planet screen must read the one kept. This asks the same of the turn rules.

## Plan of execution

1. List every read and write of planet `+0x168` in the original, straight or through its slots, and leave out the hits that are
   other structures. For each: what it decides, when in the turn, and what the port does there.
2. Put the kept value behind a `PastRules` field, so one state can be played with and without it with the same dice.
3. Measure on the original's saves and along whole games over several seeds: how often and how far the two values differ at each
   place, and how often the choice comes out different. Compare with the original's next autosaves where they can tell.
4. If choices change: network protocol, kept save, lines in `past-battles.txt` and `past-ruins.txt`, tests. If none do: take the
   rule out again and write down the findings.
5. Older saves, parity, planet screen tests, documents, plan row, handoff, pull request.

## Every use in the original, 2027-01-01

Read in the whole program's listing. `+0x168` appears in 74 instructions; most are other structures, stack places or calls
through other classes' slots. The planet's are these.

**Writes.** Two set 0: the planet as it is made (`0x69365a`) and as it is destroyed (`0x6a2b55`). One keeps the value worked out
(`0x6a7a1d`, in `0x6a79e0`, slot `0x458`). That routine is asked for in two places only: the planet's turn in the ageing step
(`0x69912f`), before its people grow and move, and after a ground battle a person fought and won (`0x595cec`).

**Reads.** Slot `0x45c` (`0x6a6cd0`) gives the value, slot `0x464` (`0x6a6ce0`) the value times the regions.

| Where | What it decides | When, against the write | The port before |
|---|---|---|---|
| `0x61dfd0`; `0x6a64b6` through slot 300 at `0x61dfb8` | Where a lost capital moves (value / 100; over 250 is no border planet) | Computer's run: kept | Anew, `capital.rs` `candidate` |
| `0x628d52`, `0x628f29`, `0x62902a`, `0x6291d3`, `0x6292a0`, `0x629446` | Which planet on the garrison lists gets troops next | Computer's run: kept | Anew, `military_ai.rs` `garrison` |
| `0x697bba` (slot `0x464`) | How threatened a planet is, so whether it asks for troops and how many | Computer's run: kept | Anew, the same |
| `0x62d5a9`, `0x62d5b5` (system slot 111) | Which threatened system is defended first. The planet's turn adds value times regions to its owner's system (`0x6a7a5f`, cleared at `0x6da295`) | Computer's run: kept | Anew, `military_ai.rs` `Threatened` |
| `0x5b972c` | Whether a planet may be offered (never above 200), and its weight | Computer's run, or a person's message: kept | Anew, `exchange.rs` `planet_items` |
| `0x5b99e6`, `0x5b99f3`, `0x5b9ae6`, `0x5b9af3` | What a planet counts for in a message (3 times the value more above 200) | The same | Anew, the same |
| `0x65d7c5`, `0x65d7d2` | Which planet gets a grant first when none is short | Budget step, before the planets' turns: last turn's | Anew, `state.rs` `grant_planets` |
| `0x683cc8` | Which planet draws a forced labourer: weight (1000 - value) / 10 | Ageing, just before the planets' turns: last turn's | Anew, `state.rs` `labour_facts` |
| `0x636afb` (slot `0x464`) | Which planet a fleet assaults | Battles, before the planets' turns: last turn's | Kept already (PR 799), `battle_missions.rs` `target` |
| `0x6a2e51` | The war loss when a planet is conquered or destroyed | Conquest: ownership check, after the planets' turns, this turn's. Destruction: in battle, last turn's | Anew, `breakaway.rs` `conquer`, `destroy.rs` |
| `0x6a67b3` to `0x6a6c66` | The planet's classes | Straight after the write | Kept already |
| `0x595cfd` | The chance that a conqueror captures a technology | Worked out anew just before, after the battle | Anew, but from before the battle, `ground.rs` |
| `0x4c9164`, `0x572dbc` | The rings (screens only) | Kept | Kept already |

**Not the planet's.** `0x671b3a`, `0x674e19`, `0x677b36`, `0x677b5a` (slot `0x45c`) and `0x4ac369`, `0x654860` (slot `0x464`) are an
empire's slots with the same numbers. The other calls of slot 111 use the answer as an object, so they are other classes' too.

**Not proven.** A system that changes hands keeps the sum of its last turn until its next one; the port adds up the kept values of the
planets the empire has now. And `0x595cfd` goes by the planet after the battle, whose dead garrison no longer counts (up to 30
points of 1000); the port's figure is from before it. Neither is a question of kept or anew, and neither was changed here.

## Measured, 2027-01-01

**How.** A scratch program outside the repository asks every computer empire for its orders twice from one state with the same dice: by
the kept values, and by values worked out anew (`PastRules::worth_anew`). Once on 89 of the original's own saves (turns 1 to about 250, 15 to
30 a game), and along four whole games of the port (seeds 1 to 4, eight computers, 150 stars, turns 1 to 120), with one more of 1.3.

| | Original's saves | Four games |
|---|---|---|
| Values read that differ | 6,743 of 8,818 planets (76%) | 104 thousand of 118 thousand (88%) |
| By more than 10 points | 2% | 4.3% |
| Mean difference, and the largest | 3.0; 296 | 4.8; 358 |
| Empire-turns with a different order | 362 of 894 (40%) | 2,195 of 4,320 (51%) |

* **Nearly all of it is garrisons.** On the saves 104 of 239 garrison orders go to another planet or the like of it with the same dice.
  Much of that is the dice: the draw is over the sum of the weights, so one point more anywhere can move it. Free of dice: of
  8,619 planets that ask for troops by the kept value 2 do not by the other, 94 ask only by the other, and 352 want another number (4%).
* **Messages** about planets: a few in a thousand empire-turns. **Grants**: 13 of 369 hand-outs differ where all orders were the same.
* **A capital's move** and **forced labourers** never came up in these games, and a planet was conquered at the ownership check three
  times (the values differed by a point at most). So those places follow from the code, not from a measurement.
* **The original's next save** tells the two rules apart by the grants (below), not by the other places: garrisons go by dice, and no message
  in the saves read had a planet.
* **1.3 games** use the same figure: along one (seed 1) 562 of 1,080 empire-turns differ. There fully built areas count in it (protocol 158).

**Against the original's next saves.** `driver.sh parity` on main (50a8c237) and with this change, three times with other dice (from 0, 100
and 200, eight each). The grants planets got match more often every time, and what planets hold with them:

| Figure | Saves | Main | Now | Gain in the three runs |
|---|---|---|---|---|
| Planet granted | `turn250` | 1,123.0 of 1,284 | 1,157.3 | +34.3, +34.8, +33.7 |
| | `long` | 4,975.4 of 6,660 | 5,006.0 | +30.6, +34.0, +34.5 |
| | `late` | 1,288.6 of 1,610 | 1,299.1 | +10.5, +11.5, +10.3 |
| Planet balance | `turn250` | 380.8 of 1,284 | 399.3 | +18.5, +19.1, +13.5 |
| | `long` | 2,948.5 of 6,660 | 2,965.5 | +17.0, +20.7, +36.1 |
| | `late` | 397.8 of 1,610 | 402.1 | +4.4, +3.6, +4.7 |

`early` and `lan` did not move. Of the others the `late` ledger (about +3), `turn250` income and `long` research rose a little each time, and five
`long` figures (gift on, infrastructure, tax rate, trade, unrest) fell each time by less than half a planet of some 7,000. The rest moved both ways. All are at or above their floors. So the original's own
saves bear out the rule for the grants.

**Whole games.** Twelve seeds to turn 120, eight computers, by the kept values, by values worked out anew, and by those with other dice from
turn 31 on, which shows what chance alone does. Means, and the mean difference from "anew" with its standard error:

| | Kept | Anew | Anew, other dice | Kept less anew | Other dice less anew |
|---|---|---|---|---|---|
| Empires left | 9.0 | 9.0 | 9.1 | 0 | 0.1 ± 0.1 |
| Planets held | 314.7 | 315.1 | 312.6 | -0.4 ± 4.5 | -2.5 ± 4.0 |
| Planets taken from another | 0.5 | 1.2 | 0.9 | -0.7 ± 0.5 | -0.3 ± 0.5 |
| Planets left to nobody | 6.4 | 6.1 | 6.8 | 0.3 ± 0.8 | 0.7 ± 1.1 |
| Wars begun | 19.3 | 19.8 | 18.8 | -0.5 ± 2.5 | -0.9 ± 2.3 |
| Units on planets | 1,349 | 1,346 | 1,375 | 4 ± 19 | 29 ± 16 |
| Treasuries together | 391,888 | 404,379 | 385,268 | -12,491 ± 10,560 | -19,111 ± 13,576 |

Whole games come out no further apart than chance puts them. The rule is matched because single orders differ, not because games do.

## The trades of 1.3 again

Protocol 159 found 205 of 586 exchanges accepted (35%) and 775 AU as the most one empire lost by trading over a game. The same 12 games (seven computers, 200
turns, `trade_values.rs`) by the kept values: 217 of 606 (36%), and 2,127 AU. To see whether the kept value does that, the 12 games were played
by both rules (`MOO3_WORTH_ANEW=1` is 159's), and 12 more seeds. 159's rule gave its own figures again to the unit.

| 24 games with the rules for fair trades | Anew (159) | Kept (160) |
|---|---|---|
| Exchanges accepted | 433 of 1,160 (37%) | 418 of 1,161 (36%) |
| Empires that traded, and that lost by it | 113, 5 | 120, 8 |
| All their losses together | 42,036 AU | 15,935 AU |
| Losses a game, with the standard error | 1,752 ± 1,213 | 664 ± 451 |
| The median loser | 775 AU | 544 AU |
| The largest losses | 25,374; 15,515; 775; 279; 93 | 10,681; 2,127; 1,862; 617; 471; 102 |

* **It is chance.** By 159's own rule the next 12 seeds have losses ten and thirty times its 775.
* **The 2,127 AU** (seed 2, empire 2) are 12 exchanges of technologies with a close friend (relation 150 to 198 in the four that cost it most), and no planet.
  The 10,681 AU (seed 14, empire 6) are 28 exchanges. The two that cost it most gave planets to a friend at relation 193 and 196, for 28%
  and 46% of their worth. At the top of the scale a quarter is enough: the way left open in [159's plan](fair-trades-1.3.md).
* **No planet was swapped at a stale value.** Of the 39 planets that changed hands, with the rules and without, none had a kept value of 0. The two values
  differ by 2.3 on average and 6 at most, and none was over the 200 that make a planet dear by one and not by the other.

## In the port

`Valuer::kept` gives the value the last turn left (`Standing::worth`), and the seven places in the table that worked it out anew ask for
it. A planet destroyed is worth 0 from then on. `PastRules::worth_anew` is the rule until network protocol 159; it draws no other dice. A
new game's first turn has no value kept yet, so it is worked out, as before.
