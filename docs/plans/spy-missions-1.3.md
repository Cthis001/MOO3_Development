# Plan: spy missions and scandals count in 1.3 (rows 10.12 and 10.28)

cthis (2026-12-31): fix them for 1.3. Bugs 23, 25, 88, 164, 224, 225 and the refund of a spy taken out of training
([original-bugs.md](../original-bugs.md)). A game of the original's rules must play exactly as before: same dice, same hashes, older
saves load.

One question decides them all: `GameState::spies_count`, which is "1.3, and not a turn of an earlier build"
(`PastRules::spies_fall_short`). The spies' own code asks it of its host.

## The seven fixes

| # | Fix | Where |
|---|---|---|
| 1 | What `ProductionSabotage`, `CivilTrade`, `CitizenFear` and `RepairFacilities` do lasts until the economy has read it | the spy step keeps the modifiers (`GameState::spy_effects`); the ageing step puts them on the empire's or planet's list of event effects, just after the senate's laws |
| 2 | `TrainingDepots`, `SupportDisrupted`, `MobilizationCenter` act as often as the row's number times a roll up to the spy's dagger, and the target hears how many | `spies::with_dagger` |
| 3 | A scandal can name the spy's owner, or an enemy the target has met, and all it costs counts | `Dice::scandal`, `accused`, `diplomatic_fallout` |
| 4 | The cover-up reads rows 0, 1 and 3 of its formula | `spies::cover_up_total` |
| 5 | A sum below 0 fails a check | `spies::under` |
| 6 | A point of fingered counts 1.5 on an escape, an operation point 0.5 where the table says so | `SpyRules::misc_exact`, `Dice::modifier` |
| 7 | A spy taken out of training gives back its share of what was paid | `Recruit::paid`, written down as it joins the line |

The effects of 1 are put on and read within one turn (the spy step comes before the ageing step), so nothing new is saved or
hashed, as with the laws ([senate-laws-1.3.md](senate-laws-1.3.md)). `Recruit::paid` is kept between turns: it is saved and hashed
only when there is one, so never in a game of the original's.

## Our own choices

Nothing in the documents settled these. The original's tables and texts decide where they say anything.

* **A. `RepairFacilities`** (`BoxDelay += 1`, three turns). No code of the original reads `BoxDelay`. The report says "Several ships
  have suffered damage and will require additional time to be repaired". So each of those turns the ships waiting in the
  target's reserve wait a turn longer: their count does not go down. Ships not waiting, and ground units, are untouched. No wait grows past
  10 turns, the original's longest.
* **B. `CivilTrade`** (`SPortEff` x 0.92 to 0.98). It goes on the list, but **nothing reads it yet**: spaceport efficiency never counts
  (bug 52) until row 10.30 is built, as with laws 3 and 25. Then it counts by itself.
* **C. A scandal's unrest raises unrest.** The original writes `MdUnrest -=`, which calms people, and tells the target "Empire
  wide unrest is increasing". The text decides.
* **D. Social state and legitimacy count as unrest.** No code of the original reads `SocState` or `GovLegit`. `Modifiers.txt` says what a point
  of each is worth: 20 for `SocState`, 20 for `MdUnrest`, 10 for `GovLegit`. So legitimacy
  is worth half of social state. That they count as unrest, and how much, is ours: half a point of unrest for a point of social state, a quarter for
  a point of legitimacy, for that turn, when the target blames nobody (`SOCIAL_STATE_PER_UNREST` and `LEGITIMACY_PER_UNREST` in
  `moo3_sim::spies`, the one place to change it). We first tried twice that: see the results.
* **E. Relations.** The fallout goes through the original's own functions for casus belli and relation (`0x5b4b50`, `0x5b1fa0`), which cut a loss to
  a third from 0 up, double it from -1 to -66, and cut it again further down. Each is applied once, as the sum of its dice. The offended core
  reaction is for good, as every `BaseCore` is.
* **F. A known enemy** is a living empire the target is in contact with, not the spy's owner, and that it dislikes: its weight is minus the
  relation and minus the target's casus belli, when that is above 0. Without one nobody is blamed.
* **G. The double agent.** There are none in the game. The adder counts when the target holds another of the owner's spies in prison as the
  missions begin: the nearest thing to a source of its own inside the ring.
* **H. Rounding.** Fingered and operation points are added up with their fractions and rounded once, so one point fingered is 2 off an
  escape, two are 3 off.
* **I. Reports.** `ScandalCorrect`, `ScandalLie` and `ScandalAccuser` are in the original's tables with texts, and nothing posts them. In 1.3 the
  accuser hears whom it blames, and the accused that it is blamed, rightly or not.
* **J. Recruits from before.** One in training in a game saved by an earlier build gives back the full price: what was paid is not known.

Computer players know nothing of these rules; they only feel them.

## Steps

1. Tests first, each seen failing: one for each fix, in `spies.rs` and in `tests/spy_missions.rs`; an original game is the same turn for
   turn as by the build before; each earlier build keeps its rule.
2. The rules, as above.
3. `PROTOCOL`, `PastRules::spies_fall_short`, the kept saves, the lines of `past-battles.txt` and `past-ruins.txt`.
4. Trial games: a dozen of 1.3 with and without the rules, same seeds, 150 turns or more, and single turns played both ways from the same state.
5. The older saves (`MOO3_RE/saves134/go.txt`), `driver.sh parity`, the client's `planet_screen` tests, fmt, clippy, all tests.
6. Rows 10.12 and 10.28, the bugs, `spies.md`, `save-format.md`, hand-off, pull request, merge.
