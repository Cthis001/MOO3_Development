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

`crates/moo3-sim/tests/power_games.rs`. Whole games need the original's files (`MOO3_INSTALL_DIR`), which the cloud does not have, so **the order of the
places, events and spy risk of real games are still to be measured**:

```sh
MOO3_INSTALL_DIR="C:/GOG Games/Master of Orion 3" MOO3_GAMES=16 MOO3_TURNS=200 MOO3_THREADS=4 cargo test -p moo3-sim --release \
  --test power_games -- --ignored --nocapture what_counting_once_does
```

It plays each seed by the rule before, by today's, and by the rule before with other dice from turn 31 on. Every 10 turns of the first it counts the same
state both ways and plays two turns from it with each.

**Natives under growth specials**, on moo3-data's made-up tables (`how_natives_under_growth_specials_grow`; 0.5 people at the start of each region). 0.74 is the
original's `spPoll`, 0.33 its `spMicrb`. The times are made up, the multipliers are not: growth is 1.35 and 3.03 times as fast as before.

| People in a region | No special | 0.74, before | today | 0.33, before | today |
|---|---|---|---|---|---|
| Turn 25 | 0.691 | 0.604 | 0.641 | 0.520 | 0.562 |
| Turn 50 | 0.874 | 0.708 | 0.781 | 0.540 | 0.625 |
| Turn 100 | 1.153 | 0.906 | 1.025 | 0.580 | 0.750 |

A special that speeds growth does less than before: under 1.5 a region has 1.300 at turn 100, where it had 1.377.

**What the made-up games show** is a way the row does not name: a higher spy risk makes computers want more spies and set more money aside for them. The
size of it there means nothing, for the made-up empires are alike and have one planet each.
