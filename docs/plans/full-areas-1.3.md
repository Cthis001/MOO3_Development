# Plan: fully built economy areas count for what a planet is worth (row 10.49)

Bug 233 of [`original-bugs.md`](../original-bugs.md), chosen for 1.3 by cthis (2027-01-01), who knows that computers will then
choose some targets differently. Games of 1.3 only: the original's games and every older save play as before, with the same
dice and the same hash.

## Today

A planet's value has a part for economy areas up to date (`0x6a6cf0`, [`planet-value-areas.md`](planet-value-areas.md)). It is
always 0, in both versions, because an area's own cost is added up by the wrong routine.

## The rule in 1.3

When every region of a planet has both its general areas built, each area that holds every building of its kind the owner knows
adds **1 point**. An area that misses one adds nothing. The port did this in both versions until protocol 149.

**It is 1 point an area, not 350.** The original divides what the area cost by what every known building of its kind costs, drops
the fraction and adds that up. 350 is only the most the sum may come to, and no planet has so many areas. The other parts of the
value come to 650 at most (people 200, land 300, defence 150).

Two limits of the rule as it is, both the original's: an area of a kind the owner knows no building for adds nothing, and an area
that holds dear buildings its owner does not know may pass without one it does.

## What changes in play

Every reader gets the value through `planet_value::Valuer`, or as the turn kept it (`Standing::worth`), so all of them change together:

| Reader | What a higher value does |
|---|---|
| `battle_missions::target` (the value kept) | The planet a side would assault is drawn by value times regions: a little likelier |
| `military_ai::garrison` | More threatened, so it asks for more troops, and is drawn a little sooner |
| `military_ai::Threatened` | Order in which threatened systems are defended |
| `capital::candidate` | A lost capital moves to the better planet; a border planet over 250 is no longer marked down |
| `GameState::grant_planets`, `labour_facts`, `planet_classes` | Who gets grants and forced labourers, and a planet's class |
| `exchange::planets` | Over 200 a planet is dear: its owner asks 3 times its value more, and never offers it |
| `breakaway::conquer`, `ground.rs`, `destroy.rs` | What a lost planet counts for in the war loss |
| Client: `kept_value` | The ring round a planet's picture, a step for each 50 points |

Which **star** a computer's fleet goes to is not among them: no value is read there. So the direct effect on attacks is the choice of
planet within a system, and the rest comes by way of troops, grants and relations.

## Steps

1. Tests first (`crates/moo3-sim/tests/full_areas.rs`, and one in `crates/moo3-net/tests/saves.rs`), seen to fail.
2. `PastRules::full_areas_idle` for 1.3 games of protocols 150 to 157, and `GameState::full_areas_count`, which asks it with the edition.
3. Protocol 158 (157 is another thread's and merges first), a planet with full areas in the kept 1.3 game, its two kept saves and
   the lines in `past-battles.txt` and `past-ruins.txt`.
4. Measure how much the rule changes what computers attack (below).
5. Bug row, plan row, `ai.md`, `save-format.md`, handoff.
6. Before the merge: the older saves, parity, and the client's planet screen tests.

## Measured, 2027-01-01

**How.** 16 seeds (1 to 16), 200 turns each, on the original's own rules: "2 Arm Galaxy, Large" (150 stars), eight computers of
races 1 to 8, average difficulty, version 1.3 as on main at protocol 155. A scratch program outside the repository played each seed three
times: without the rule (`advance_by` with `PastRules::full_areas_idle`), with it, and a control without it that has other dice from turn
31 on (another `GameState::seed`). `probe off|on|ctrl SEED 200 A OUT`. The New Orions are left out of the counts of choices.

### How many points

Planets of the eight computers and breakaways in the games without the rule, all seeds together:

| Turn | Planets | With points | Mean points of those | Most | Their mean value without the points |
|---|---|---|---|---|---|
| 50 | 1,145 | 436 (38%) | 4.1 | 11 | 243 |
| 100 | 3,651 | 1,284 (35%) | 8.3 | 21 | 286 |
| 150 | 6,697 | 2,942 (44%) | 7.9 | 22 | 328 |
| 200 | 8,055 | 4,822 (60%) | 8.6 | 24 | 340 |

So a planet that gains at all gains about 2 to 3% of its value.

### Direct effect: one turn from the same state with the same dice

Along each game played without the rule (3,200 turns):

* **Which planet to assault.** 12,229 choices by computers in a system where they fight, 6,966 of them between two planets or more. With the
  points **65 choices differ (0.5%; 0.9% of those with something to choose)**, 39 of the 8,519 that led to an assault. Over all choices
  the chance of picking another planet moved by 0.28% on average, 10% at most.
* **What is chosen.** Over all choices the chosen planet's value without the points is 221.5 both ways, and it has 2.88 full areas
  both ways. In the 65 that differ: 8.6 full areas and 291 with the rule,
  6.8 and 281 without. In 45 the planet has more points than the other, in 15 as many, in 5 fewer.
* **Which star to attack.** None of the 13,433 orders that send forces to attack or land troops differ, as expected: they never read the value.
* **Everything else.** 0.6% of all orders differ. Of those (1,000 turns of seeds 1 to 6) 91% are about garrisons and 8% about research.
  The research orders do not read the value themselves, so something the turn does with it must move them; not traced.

### Whole games

Average a game at turn 200. The differences are between games of the same seed, with their standard deviation between seeds and standard error:

| | Without | With | With less without | Spread (s.e.) | Control less without | Spread (s.e.) |
|---|---|---|---|---|---|---|
| Assaults on planets chosen (one a turn and battle) | 532 | 550 | +17 | 107 (27) | -11 | 130 (32) |
| Ground battles (one a turn) | 4.3 | 4.6 | +0.3 | 3.2 (0.8) | -1.3 | 3.8 (1.0) |
| Planets taken by force | 2.4 | 2.6 | +0.1 | 2.5 (0.6) | -0.4 | 1.9 (0.5) |
| Wars begun | 34.8 | 37.3 | +2.5 | 12.4 (3.1) | +1.3 | 6.1 (1.5) |
| Empires left | 8.06 | 8.00 | -0.06 | 0.2 (0.06) | -0.06 | 0.2 (0.06) |
| Planets owned | 512 | 515 | +3 | 14 (3) | +6 | 20 (5) |
| Full areas of the planets assaulted, of their places | 15.8% | 14.7% | -1.1 | 5.7 (1.4) | +0.8 | 5.2 (1.3) |
| Their value without the points | 206 | 208 | +2 | 17 (4) | +8 | 15 (4) |

**Every difference is within chance**, and other dice alone move the same figures about as much. With 16 seeds a
change of about 14% in assaults would most likely have shown, a smaller one need not. Planets taken by force are so few that only a change
of about 70% would.
The games with and without the rule part between turn 7 and 32.

## Checked before the merge, 2027-01-01

On this PC, with main at protocol 157 taken in:

* **Older saves:** all 247 (`MOO3_RE/saves134/go.txt`) load to their last turn.
* **`driver.sh parity`:** every figure of the five sets is at or above its floor, none skipped, and each is the same as on main before this rule.
* 57 planet screen tests with the original installed, 46 tests against the original's own saves, 22 tests of kept saves and the 5 new ones pass.
* The lines of protocol 158 in `past-battles.txt` and `past-ruins.txt` repeat those of 157: a game of the original's does not change.
* GitHub: Windows, Linux and macOS pass.
