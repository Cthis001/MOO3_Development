# Handoff: power and natives' specials counted rightly in 1.3 (row 10.39), 2027-01-02

## What this thread did

[Plan, with the rules, who reads the power, and the figures](../../plans/count-power-right-1.3.md). Network protocol 175.

* In a game of 1.3 an empire's power counts each planet's people once, its own at 6 each and everyone else at 1. The original adds the first planets'
  people again for each later planet, all at 1 but for natives under a Human empire.
* A special on a planet nobody owns counts once: growth, the most people there, migration, and how empires judge it, homeworlds included.
* A game of the original's is as it was: same hashes, same dice. Earlier 1.3 games load by `PastRules::counts_repeat`.

## For the next threads

* **Row 10.22** (whom computers pick as enemies) weighs the places: they are right in 1.3 from here on (`events.ranks`).
* The power also decides the spy risk, by a third of the **difference** of two powers, so its scale counts there, not only the order. The risk decides
  how many spies a computer wants and its money for them.
* A rule about planets that is read deep in the population code can stand in `RaceRules`, as `specials_once` does. `GameState::read_races_by` keeps it in step
  with the version and the rules a turn is played by; a test that changes `GameState::edition` by hand must play a turn by `advance_by` for it to count.
* Measured in 64 whole games of 200 turns: 57% of the places are others, the leader in 29% of the states, and the New Orions stand 1.9th in the mean
  instead of 3.4th. Wars, conquests, events and spies change no more than by other dice. So row 10.22 gets other places to weigh, not another game.
* `power_games.rs` needs `MOO3_INSTALL_DIR` to say anything of real games; 48 games take half an hour with two threads.

## What QA can check

* In a game of 1.3 saved by an earlier build, the lines of HISTORY on the Victory screen jump on the first turn played. Not a fault.
* In a new game of 1.3 the power starts higher than in one of the original's with the same seed, and grows more slowly with many planets.
* In a game of the original's none of this changes.

## Checks

One run on `4e5725f4` (2027-01-02), which has the rules of protocols 172, 174 and 175:

| Check | Result |
|---|---|
| 77 older saves of 1.3 | 77 load; 75 with the last turn and state hash of `go13.tsv`, 2 with another hash, see below |
| 247 older saves, all of the original's rules | 247 load, each with the turn and state hash of the run for 172 and 174 |
| `driver.sh parity` | 6 of 6, every set of saves compared, no floor missed |
| `driver.sh saves-tests` | 46 pass; the three that skip comparisons pass with `MOO3_COMPARE_DIR` on their saves |
| planet screen tests | 58 pass |

**The two with another hash** (`saves__AutoSaveHistory__AutoSave_00001`, `gV-saves__AutoSaveHistory__AutoSave_00001`) are 1.3 games with no turn played.
With this rule switched off both give the old hashes. No turn says which build began them, so `SaveGame::replay_started` begins them by today's rules, and the first state holds each empire's power.
Nothing played is lost.
**An unplayed new game takes the newest rules**, so its hash moves with each rule that touches the first state. New hashes, now in `go13.tsv`:
`c84009aca5fca939` and `bd6b7d70e1950d8e`; the list before is kept beside it as `go13-2027-01-02-before-175.tsv`.
