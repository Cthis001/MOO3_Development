# Plan: power and natives' specials counted rightly in 1.3 (row 10.39)

cthis chose bugs 35 and 109 of [original-bugs.md](../original-bugs.md) for 1.3 on 2026-12-31. How the original does it:
[random-events.md](../reverse-engineering/random-events.md), "Power", and [population.md](../reverse-engineering/population.md), "Specials count
twice". A game of the original's keeps both, with the same dice and hashes. Network protocol 175, one entry,
`PastRules::counts_repeat`, asked by `GameState::counts_once`.

## The rules in 1.3

1. **Each planet's people count once** in an empire's power, whatever the order it came to have its planets in.
2. **An empire's own people are its own**: each counts 6 (`RacePopMult` 4 and `SpeciesPopMult` 2), everyone else 1, with or without
   a capital. This is what the original does for an empire without a capital. So another empire's people of the same species count as others,
   and natives under a Human empire count 1, not 4.
3. **A special on a planet nobody owns counts once**, in growth, in the most people a region holds, in what pulls migrants, and where an empire
   judges the planet, the search for homeworlds included. A planet settled this turn still has an unowned planet's lists: once as well.

Unchanged, in both versions: a region with any unrest counts none of its people in the power; a planet settled where nobody lived does not
read its own specials on the turn of the landing; fields, treasury, ships, troops and buildings count as they did.

The rule for specials stands in the game's race rules (`RaceRules::specials_once`), where every reader has it at hand; `GameState` keeps it in step
with the version and the rules a turn is played by.

## Who reads the power

| Reader | What it reads |
|---|---|
| `events::strike` | The place: how likely an event is a good one |
| `spies::power_risk` | A third of the difference of two powers, for or against by their places. The risk then decides how many spies a computer wants (`finance_ai`) and so its money for them, what a spy's upkeep is, and its checks |
| `senate`, `senate_ai` | The places settle ties; the New Orions fear the first two when a third or twice more would reach their own power |
| `foreign_ai`, `exchange`, `ai::answer_messages`, `military_ai` | The places, in weights |
| HISTORY on the Victory screen | The power of every turn |

## Steps

1. Tests that fail (`crates/moo3-sim/tests/power_counts.rs`, one in `crates/moo3-net/tests/saves.rs`), then the rule.
2. Protocol 175, one `PastRules` entry, the field in `in_a_turn`, kept saves, the lines of `past-battles.txt` and `past-ruins.txt`.
3. A measuring tool (`tests/power_games.rs`): the same seeds by the old and the new rule and with other dice. Figures here.
4. Plan row, bug rows, draft pull request, handoff.
5. After the coordinator's word: the older saves with the set of 1.3 games, parity, planet screen tests. Then, after its word again, the merge.

## Figures

Measured 2027-01-02 with `crates/moo3-sim/tests/power_games.rs` and the original's files: 64 games of computers alone, 200 turns each, on a small
cluster (seeds 1 to 16, then 17 to 64 as a check of the first). Each seed is played by the rule before, by today's, and by the rule before with other
dice from turn 31 on. 48 games take half an hour with two threads:

```sh
MOO3_INSTALL_DIR="C:/GOG Games/Master of Orion 3" MOO3_SEED_FROM=17 MOO3_GAMES=48 MOO3_TURNS=200 MOO3_THREADS=2 cargo test -p moo3-sim \
  --release --test power_games -- --ignored --nocapture what_counting_once_does
```

**The same state counted both ways** (every 10 turns; seeds 17 to 64, and the first 16 agree)

| | |
|---|---|
| Empires that get another place | 57%; 24% move two places or more |
| States with another empire in first place | 29% |
| Mean place of the New Orions | 3.4 before, 1.9 today |
| Chance that an event is a good one | moves 9.5 points, in the mean |
| Spy risk | another for 15% of the pairs, mean 1.346 before and 1.333 today |
| Orders of the next two turns that differ | 2.5% |

**Whole games** (a game's mean, seeds 17 to 64; the difference with twice its error)

| | Before | Today | Difference | By other dice alone |
|---|---|---|---|---|
| Changes of place | 296 | 245 | -50.7 ±20.3 | -7.7 ±18.4 |
| Good events | 91.6 | 90.1 | -1.5 ±3.1 | -3.7 ±3.5 |
| Good events of the stronger half | 19.9 | 18.7 | -1.2 ±1.7 | -0.8 ±1.5 |
| Bad events of the stronger half | 61.8 | 63.9 | +2.2 ±2.8 | +1.3 ±3.1 |
| Spies, mean of the turns | 22.7 | 23.0 | +0.3 ±0.6 | -0.1 ±0.5 |
| AU for spies, a turn | 11,650 | 11,756 | +106 ±437 | +16 ±430 |
| Pairs at war, a turn | 5.69 | 5.45 | -0.23 ±0.39 | +0.08 ±0.29 |
| Planets that went to another empire | 3.0 | 3.1 | +0.1 ±1.0 | -0.7 ±1.2 |
| Planets owned | 146.0 | 146.6 | +0.6 ±2.1 | +1.4 ±2.1 |
| Product of the empires, thousands | 1,305 | 1,357 | +52 ±73 | +22 ±54 |

So **who stands where changes a lot, and how the games go does not**: places change hands a sixth less often, and nothing else holds on the fresh seeds.
The first 16 games also showed more spies (+1.2 ±0.8), planets (+3.1 ±3.0) and product (+97 ±92 thousand), each just past its error; the next 48 did
not. Product rose in both sets, so a rise of a few percent is not ruled out. About one planet a game has natives under a growth special, too few for these
games to say anything of them.

**Natives under growth specials**, on moo3-data's made-up tables (`how_natives_under_growth_specials_grow`; 0.5 people at the start of each region). 0.74 is the
original's `spPoll`, 0.33 its `spMicrb`. The times are made up, the multipliers are not: growth is 1.35 and 3.03 times as fast as before.

| People in a region | No special | 0.74, before | today | 0.33, before | today |
|---|---|---|---|---|---|
| Turn 25 | 0.691 | 0.604 | 0.641 | 0.520 | 0.562 |
| Turn 50 | 0.874 | 0.708 | 0.781 | 0.540 | 0.625 |
| Turn 100 | 1.153 | 0.906 | 1.025 | 0.580 | 0.750 |

A special that speeds growth does less than before: under 1.5 a region has 1.300 at turn 100, where it had 1.377.
