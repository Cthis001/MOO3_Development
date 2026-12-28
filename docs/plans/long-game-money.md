# Plan: the long game's gross income and treasury (part of row 7.4)

The gap: of the 654 computer empire turns in the original's 100-turn game
(autosaves 30 to 100, one turn from each save against the next), gross and
treasury matched in few. Sort the misses, fix those a rule causes, and say
what is chance.

## How it was measured

`crates/moo3-sim/tests/money_causes.rs` (ignored; needs the install and
`MOO3_COMPARE_DIR`) plays each turn 16 times with other dice and writes every
figure beside the save's. Two numbers follow for each figure: how often a run
matches the save, and how often two runs match each other. The second is as
high as the first can get when every rule is right, since the original's dice
are not in the saves.

## What was wrong, and is fixed (`PROTOCOL` 48, `PastRules::before_prompt_footing`)

1. **Moons** help a planet's mines and farms by what most of its people make of
   them, not its owner's race.
2. **Clearing specials**: the upkeep a planet keeps for the next orders has a
   cap that goes by its grants alone, as its taxes are not in yet.
3. **Spy money** given last turn counts as spending in the military's band. 56 of
   587 budgets came out exact with it that did not without, 2 came out a few AU
   worse. The saves show this; the place in the exe was not found.
4. **The war footing** goes by the border policies ordered the same turn, and what
   the computer orders after it knows both. In all 733 empire turns the saved
   footing fits the saved policies; the port was a turn late in 71.
5. **The room for research grants** takes off what the last planet bought: the last
   the empire came to have, not the farthest out in its newest system.

## Exact turns of 654, mean of 16 runs

| Figure | Before | After | Two runs with each other |
|---|---|---|---|
| gross | 189.1 | 199.2 | 201.2 |
| taxes in | 202.2 | 211.6 | 213.8 |
| treasury | 113.1 | 127.6 | 140.8 |
| planet grants | 390.6 | 451.9 | 464.0 |
| military grants | 383.6 | 440.1 | 451.5 |
| research | 409.9 | 484.8 | 496.0 |
| unrest | 424.3 | 479.0 | 487.8 |

The last column was higher before (201.1 for gross, 150.4 for the treasury): the
war footing now takes its dice a turn earlier, so runs differ more.

Two checks on other saves. On turn 201 of the Klackon game the planet screen of
Achird now reads 3777 Production Points as the original's did, not 3778. In
autosaves 6 to 10 the grants match in fewer turns of 36 than before (29 to 30 from
31), so four floors of `early.tsv` were set anew: those empires' footings mostly
stay where they are, which the late rule got right by luck. Whenever the footing
is drawn right there, the four items nearly always come out exact.

## What is left

* **Gross and taxes** are at the level of chance. The misses start with what a
  governor or the military AI drew to build, forced labour and migration.
* **The treasury and the budget** are 9 to 13 turns under it. In 69 turns
  the taxes and all four items are each reached by some run and only the sum is
  not. One turn in ten an adviser puts half of what is left into spy money, which
  shrinks every other item; the saves do not say when.
* **Explained 2026-12-28** ([plan](late-game-treasuries.md)): the New Orions in turns 90 to 99 of this game come out 177 to
  3,161 AU above the port's best run in most turns, with all their budget items
  exact. The money is half the price of the warships they scrap past the most
  they keep in reserve (`0x639640`), which the port now does too.
* **Not explained**: the whole of one empire's planet upkeep is about 4% off in two
  turns (Zpalapaakt 30, JR-483-KAIC 45).
