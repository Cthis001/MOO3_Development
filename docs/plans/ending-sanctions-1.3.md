# Plan: computer empires end some sanctions and embargoes in 1.3 (row 10.51)

cthis chose this on 2027-01-02 ("Let them end some"), after the trial games of [row 10.21](sanctions-trade-1.3.md) showed that computers never end one.
A game of the original's keeps its rule. Network protocol 181, `PastRules::punishments_last`, asked by `GameState::punishments_end`.

Each figure is marked **(original)** when it stands in the original's tables or code, **(ours)** when it is our own choice.

## Why none ends in the original

* `LottryWt` of the three endings is 0 in `ForeignRelations.txt`, so nothing is ever drawn.
* Their `AskingCheck` is 0 and must not be passed by a roll of 1 to 100 plus the other's attitude, which two empires that get on seldom meet.
* Easing an embargo goes by the bounds of raising sanctions to one: a relation of -110 or less, where nobody eases anything.
* None is thought of while the two have a treaty or an agreement.

## The rule

1. **When**: an empire has sanctions or an embargo on another, they are in contact and not at war, and the relation is within the ending's own
   bounds in the sheet **(original)**: from -13 to end sanctions, 14 to ease an embargo to sanctions, 38 to end it. Friends with a treaty or an agreement end
   theirs too **(ours)**.
2. **How often**: a chance of 10 in 100 each turn for each ending that is possible **(ours)**. Against the other pronouncements of that turn an ending weighs
   5, easing 12 and ending sanctions 20, as the promises to do so weigh in an exchange **(original)**.
3. **Not** while the Senate punishes the other and the empire sits in it **(original)**.

To be settled by the first trial games: an embargo costs the relation up to 6 points a turn, so the sheet's bounds may hardly ever be reached. If so, they get figures of
our own, above those at which a punishment is imposed (-62, -110, -158), so that none is ended and imposed again at once.

Not part of it: what a person is offered. `End Sanctions` stays out of the list against an empire one has an agreement with, as in the original.

## Steps

1. The rule with tests (`crates/moo3-sim/src/foreign_ai.rs`, `tests/sanctions.rs`), `PastRules` entry.
2. `tests/sanction_games.rs` counts how long punishments last and what relation is reached under them. 12 pairs of games on the PC; settle the figures.
3. 24 more pairs with the figures chosen. Report them to cthis.
4. Protocol 181, kept saves, documents, draft pull request. After the coordinator's word: older saves with the 1.3 set, parity, merge commit, handoff.

```sh
MOO3_INSTALL_DIR="C:/GOG Games/Master of Orion 3" MOO3_GAMES=12 MOO3_TURNS=200 MOO3_THREADS=4 cargo test -p moo3-sim --release \
  --test sanction_games -- --ignored --nocapture what_sanctions_do
```
