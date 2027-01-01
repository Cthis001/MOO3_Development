# Handoff: computers judge whether a trade is fair in 1.3 (rows 10.10 and 10.20), 2027-01-01

## What this thread did

[Plan, with the design and the trial games](../../plans/fair-trades-1.3.md). Network protocol 159.

* In a game of 1.3 a computer empire weighs a first offer of an exchange (`exchange::judge`): it must get at least the share of `MinTradeAmt` for
  what it gives, by how the two get on. Below that it asks for what makes it fair (`exchange::make_fair`) or refuses.
* Since protocol 163 a planet costs its full worth at least, whatever the relation (`GameState::planets_cost_full`, `exchange::least`). Until then a friend held
  at the top of the scale gave about one planet in 9 turns for technologies worth two fifths of it. This is a design choice of ours within
  row 10.10; cthis has not been heard on it. Saves of protocols 159 to 162 load by `PastRules::planets_sold_cheaply`.
* A demand sours the relation by its size and is accepted less the more it asks for (`diplomacy::demand_size`). The tone of a message counts.
* The five smaller faults of row 10.10 (bugs 58, 61, 62, 64, 65) are put right.
* A game of the original's is as it was: same hashes, same dice, same saves. 1.3 games begun before protocol 159 load by
  `PastRules::trades_unweighed`.

## The commits of protocols 161 to 163

One run of the 247 older saves stands for all three, so a refused save can be traced to its rule:

| Protocol | Rule | Commit | Pull request |
|---|---|---|---|
| 161 | `PastRules::spies_fall_short` | `a2c5f43f` | 907 |
| 162 | `PastRules::tribute_never_cleared` | `a759495e` | 906 |
| 163 | `PastRules::planets_sold_cheaply` | `224f7f5c` | this one |

The run used the code of `224f7f5c`, which has all three. All 247 load (2027-01-01). On the same code parity is at or above every floor,
and the 46 original-save tests and the 58 planet screen tests pass. 907 and 906 must be merged before this one.

## For the next 1.3 threads

* **Ask `GameState::weighs_trades`.** The rules of diplomacy are handed about without the game, so the one place that needs it there reads
  `DiplomacyRules::demands_sour`, set for the turn in `GameState::diplomacy_turn`.
* **The tone's figures** are `DiplomacyRules::tone` and `tone_missed`. `emphasis` and `missed_by` stay 0, as the original reads them.
* **`trade_values.rs`** compares trades in whole games, and puts the same offers to both rules with the same dice (`put_to_both`). Use the second for
  what a rule does by itself: two sets of games differ by more than the rule does.
* **A new entry of `PastRules::ALL` goes first**, so a test must find the entry it means by its field, not by its place.

## A figure to distrust

The worst trading loss of 775 AU, in the first version of the plan and in PR 901, is from 12 games and was a mild draw. Over 24 seeds the rules of
159 have single losses of 25,374 and 15,515 AU, and with remembered planet values (160) of 10,681 at most
([kept-planet-value.md](../../plans/kept-planet-value.md), PR 905). The three largest were planets sold cheaply to a
close friend. With planets at their full worth the same 24 seeds lose 2,616 AU in all instead of 15,935, and 2,127 at most. Judge a rule here by 24 seeds or more, by all losses together and not by the largest.

## An offer that gets no answer

QA offered an ally (Isiaraa, relation 138) a swap on turn 75 and another on 76, and saw no answer. Replayed from QA's saves, turn for turn:

* **Turn 75: silence, by the original's rule.** The ally rolled a counter-offer and found nothing in its price range, so it gave no order
  ([original-bugs.md](../../original-bugs.md), 236). Before protocol 159 the same dice refused the swap. 159 makes silence no more common with a close
  friend (22% of offers, 26% before), and a little more at relations 0 to 59 (3.5%, 2.5% before).
* **Turn 76: accepted.** The answer shows on turn 78, and QA's last save is of turn 77.
* **For QA:** an offer is read in the turn it is sent, answered in the next, and the answer shows two turns after the offer. Look then, not before.
* **In 1.3 the empire is to refuse instead** (cthis, 2027-01-01): plan row 10.50, a rule of its own with its own protocol number, not built here. Only the
  silence of an empire that finds nothing to ask for changes; a rolled "no answer" and an offer put off stay.
* **Where it is:** `answer_messages` in `crates/moo3-sim/src/ai.rs`, the branch `if answer == status::COUNTER`. When `exchange::counter` gives `None`, it goes on
  to the next message and pushes no order. The branch above it, for an unfair swap, already sends `REFUSED` when `exchange::make_fair` finds nothing.
  In the original it is `0x620a70` with the draw `0x6209b0`. The branch serves every proposal, not only swaps.

## Left, as leads

* To declare war on a third empire counts as 110 to 200 AU, the relation between the two who deal. That is cheap late in a game.
* Planets with people of their owner's kind are worth more now as gifts too, so such a gift warms its receiver more.
* Empty land of a planet still counts nothing.
* **Which value of a planet the rule reads.** What a planet over 200 costs its owner besides (bug 62) goes by the value worked out
  anew when the message is made (`planet_value::Valuer::value` in `exchange::planet_items`), in both versions. PR 897 found that the
  original reads the one kept from the planet's last turn there (`+0x168`), which is `planet_value::kept_value`. Left as it is here. "Match remembered
  planet values" follows as protocol 160 and makes a planet's price in exchanges read the kept value, in 1.3 too. The 1.3 rule
  only chooses whose side it is added to, so it follows whatever that line reads.
* A computer picks the tone of its own messages by dice, not by what would work.

## The comparison games again

Both sets are `what_trades_are_worth` in `crates/moo3-sim/tests/trade_values.rs`, in a release build. Each game is played twice from the same start, with
`PastRules::trades_unweighed` and without it. In Git Bash, from the root of the repository:

```sh
export MOO3_INSTALL_DIR="C:/GOG Games/Master of Orion 3"
# The 12 pairs: seven computer empires, 200 turns. About 4 minutes on 8 threads.
MOO3_GAMES=12 MOO3_TURNS=200 MOO3_DICE=0 cargo test -p moo3-sim --release --test trade_values -- \
  --ignored --nocapture what_trades_are_worth
# The 4 pairs with a person who demands each turn, every accepted trade printed. Half a minute.
MOO3_BEGGAR=2 MOO3_TRACE=1 MOO3_GAMES=4 MOO3_TURNS=150 MOO3_DICE=0 cargo test -p moo3-sim --release --test trade_values -- \
  --ignored --nocapture what_trades_are_worth
```

* **Seeds:** game n, counted from 1, has the seed n times `0x9e3779b97f4a7c15`, kept to 64 bits. `MOO3_SEED_FROM=5` begins at game 5. The trace
  counts its games from 0, so its "game 2" is n = 3.
* **Settings:** galaxy `D` (Small Cluster, 50 stars), star lanes `H`, 7 empires of races drawn by the seed (`MOO3_COMPUTERS`), difficulty 0
  (`MOO3_DIFFICULTY`), specials 0, event frequency 1, all three victories on, edition 1.3. All are the defaults.
* **The person** is the first empire, gives no other order, and demands of every empire it has met its dearest technology, in the plain
  tone (emphasis 3). `MOO3_BEGGAR=1` offers its cheapest technology for it instead.
* `MOO3_AGAINST=159` compares with the rules of protocol 159 instead, where a planet went by the same share as anything else. The same holds for
  `what_a_friend_gives_away` (`MOO3_GAMES=4 MOO3_TURNS=60`).
* `MOO3_DICE` only counts how the same offers fare by both rules; it changes no game. The figures of the 12 pairs are from before the merge of PRs 897
  and 899; the 4 pairs gave the same figures before and after it. A later rule can change all of them.

## What QA can check

In a new game of 1.3, offer a neutral empire your cheapest technology for its dearest: it should never say yes, and now and then ask for something
more. Offer about as much as you ask for: it should accept now and then, and more often on better terms. Ask it for a planet as a demand: the
relation falls at once. In a game of the original's nothing changes.
