# Plan: computers judge whether a trade is fair in 1.3 (rows 10.10 and 10.20)

cthis chose both rows for 1.3 on 2026-12-31 ([original-bugs.md](../original-bugs.md) rows 57, 58, 60 (swaps), 61, 62, 64, 65 and
"How an offer is worded never changes the answer"). How the original does it:
[diplomacy.md](../reverse-engineering/diplomacy.md), passes 46, 50 and 182 to 185. A game of the original's keeps every step of that.

Each number below is marked **(original)** when it stands in the original's tables or code, even if the original never used it there, and
**(ours)** when it is our own choice.

## The new rule: how unfair a trade a friend still accepts

A computer empire that gets a first offer of an exchange adds up, by its own reckoning, what it would get and what it would give.

1. **The least it must get** is a share of what it gives, by how the two empires get on: the table `MinTradeAmt` **(original)**. The
   original uses it only to put an exchange together (an empire gives that share of what it asks for). Here it also says what the other
   side accepts **(ours)**, so what one computer offers is about what another takes.

   | Relation | Feud | Wary | Neutral | Relaxed | Cordial | Friendly | Solidarity |
   |---|---|---|---|---|---|---|---|
   | Least it gets for 100 given | 158 | 108 | 91 | 75 | 58 | 41 | 25 |

2. **Below that it never accepts** **(ours)**. Where the roll says accept or counter, it asks for one thing more that makes the trade fair;
   if there is none, it refuses. What it asks for costs the other no more than a counter-offer may, 8.8% of its gross product **(original)**.
3. **At or above it, the roll decides** as in the original, and a better offer helps: half of each percent above the least is added to
   the roll, 50 at most **(ours)**. An exchange that asks for nothing gets the 50.
4. **The chance that a strong empire gives in to a weak one** (a refusal of an empire placed more than 2 below turns into acceptance, the
   likelier the later in the game **(original)**) does not apply to an unfair exchange **(ours)**.
5. **A counter-offer to its own exchange**: the roll that accepts one whatever it costs **(original)** counts only if the whole trade is
   then still fair by point 1 **(ours)**. The other way to accept it, by what it costs, stays **(original)**.

## The rest of row 10.10

* An exchange that one item makes fair is sent (58).
* Land with people of the empire's own species is worth what other land is, and its people 1.7 or 1.2 times **(original figures)**, instead of
  only the latter (61). Empty land still counts nothing.
* A planet worth more than 200 costs its owner 3 times that more, also when it is asked for (62).
* What a counter-offer asks for counts by what giving it costs (64).
* Once the sender has answered a counter-offer, the computer that made it leaves it at that (65).

## Row 10.20

* **A demand's size** is 400 times what is asked for over the giver's gross product, 100 at most **(original)**: a quarter of the product is
  the most. Reading it costs the relation that many diplomacy points (as with every loss, a third of them while the relation is above
  0, twice as many a little below), and its value to the one who answers is that much lower **(original)**; the original meant both
  and always found a size of 0.
* The chance that a strong empire gives in to a weak one shrinks with the size, to none at 100 **(ours)**.
* **The tone** counts in every answer by `EmphasisModifiers` and `MissedByModifier` **(original figures)**: 60 for begging or demanding, 30,
  10 and 5 for stating, times 1 when the tone is what the other's mood wants, 0.4 one step off, 0 two off, and down to -0.8. Moods near
  the middle are the likeliest, so a strong tone is a gamble.

## How

* `GameState::weighs_trades`: 1.3 and not `PastRules::trades_unweighed`. No new state, no change of an original game's dice or hash.
* The tables of the tone are read into fields of their own; the original's stay 0.

## Steps

1. This plan.
2. Failing tests (`crates/moo3-sim/tests/fair_trades.rs`, and unit tests), with the original's answers unchanged; then the rules.
3. Compare: the same starts and seeds in 1.3 with and without the rules, offers made, accepted, refused, and the net value given away.
   Change the figures marked ours if computers refuse everything or give themselves away.
4. Protocol 161, `PastRules::trades_unweighed`, the kept saves, the lines in `past-battles.txt` and `past-ruins.txt`.
5. Quick tests, format, Clippy. Then, in turn with other threads, the older saves, `driver.sh parity` and the client's `planet_screen`.
6. Plan rows, original-bugs.md, diplomacy.md, save-format.md, handoff, pull request.
