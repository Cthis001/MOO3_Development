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
3. **At or above it, the roll decides** as in the original, and a better offer helps: a quarter of each percent above the least is
   added to the roll, 25 at most **(ours)**. An exchange that asks for nothing gets the 25.
4. **The chance that a strong empire gives in to a weak one** (a refusal of an empire placed more than 2 below turns into acceptance, the
   likelier the later in the game **(original)**) does not apply to an unfair exchange **(ours)**.
5. **A counter-offer to its own exchange**: the roll that accepts one whatever it costs **(original)** counts only if the whole trade is
   then still fair by point 1 **(ours)**. The other way to accept it, by what it costs, stays **(original)**.

6. **A planet costs its full worth at least**, whatever the relation **(ours**, since protocol 162**)**: where the table's share is under 100%, a planet an
   empire gives counts by 100%, and the other things in the same swap by their share. In a feud and among the wary the share is above 100% and
   holds for planets too. Technologies are copied and a planet is lost, which is why a friend does not sell one for a quarter.
   * A counter-offer that would have an empire give a planet must be fair by this, also where the original's way by cost would take it.
   * A computer that puts a swap together offers 100% at least for a planet it asks for, by what the planet is worth to itself, and
     none of its own in a swap it would refuse. It asks for no planet on top of a swap that would then be unfair to the other by this rule.
     Its first offer for a planet can still be too low for the owner, who reckons by what losing it costs; then the owner haggles or refuses.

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
4. Protocol 159, `PastRules::trades_unweighed`, the kept saves, the lines in `past-battles.txt` and `past-ruins.txt`.
5. Quick tests, format, Clippy. Then, in turn with other threads, the older saves, `driver.sh parity` and the client's `planet_screen`.
6. Plan rows, original-bugs.md, diplomacy.md, save-format.md, handoff, pull request.

## Trial games (2027-01-01)

`crates/moo3-sim/tests/trade_values.rs` plays the same new games of 1.3 with and without the rules. Worth is in AU, by the reckoning of the
empire meant.

**Seven computer empires, small cluster, 12 games of 200 turns each way:**

| | Without | With |
|---|---|---|
| Exchanges sent | 480 | 586 |
| Accepted, refused, countered, left open | 110, 285, 0, 110 | 205, 228, 24, 145 |
| What those who accepted got, for what they gave | 83,512 for 111,347 | 129,167 for 96,192 |
| What those who offered got, for what they gave | 128,069 for 45,193 | 163,933 for 69,876 |
| Accepted for less than half of what is given | 9 | 11, all between close friends |
| The empire that lost most by trading, over a game (see below) | -14,213 | -775 |
| Counter-offers taken, refused | 0, 1 | 11, 13 |
| Peace, treaties and trade agreements accepted | 1,591 of 2,640 | 1,612 of 2,612 |
| Pairs at war, share of the time | 0.287 | 0.277 |
| Technologies known at the end, all empires | 13,541 | 13,140 |

**The 775 AU were a mild draw.** They come from these 12 games alone. The thread for protocol 160 played the rules of 159 over 24 seeds, these 12 and
the next 12 ([its plan, "The trades of 1.3 again"](kept-planet-value.md), which comes with PR 905 and has the seeds and the command):

| 24 games with the rules | By 159 | By 160 (remembered planet values) |
|---|---|---|
| Exchanges accepted | 433 of 1,160 (37%) | 418 of 1,161 (36%) |
| Empires that traded, and that lost by it | 113, 5 | 120, 8 |
| All their losses together | 42,036 AU | 15,935 AU |
| The largest losses | 25,374; 15,515; 775; 279; 93 | 10,681; 2,127; 1,862; 617; 471; 102 |

So the rules of 159 do not keep a single empire from a large loss. Few empires lose by trading at all, and that the difference between 159 and 160 is
chance is that thread's finding. Traced here, every loss above 2,200 AU is a planet sold cheaply to a close friend:

| Loss over the game | Seed, empire | What it gave, for what (worth to itself) | Relation |
|---|---|---|---|
| 25,374 (159) | 13, 6 | On turn 184 one planet worth 35,958 for three technologies worth 10,483 (29%) | 191 |
| 15,515 (159) | 22, 7 | On turn 196 one planet worth 32,760 and two technologies, 34,825 in all, for two technologies worth 14,222 (41%); gains elsewhere | 193 |
| 10,681 (160) | 14, 6 | Two planets worth 13,182 and 8,424 for 28% and 46%, and two of 2,200 for about two fifths | 193 to 199 |

**With point 6.** The same 24 seeds, by the rules of 160 with and without it (`MOO3_AGAINST=159`, `MOO3_GAMES=24`):

| | Without point 6 | With it |
|---|---|---|
| Exchanges accepted, refused, countered, left open | 418, 467, 30, 240 | 408, 441, 15, 226 |
| Those who accepted got, for | 313,795 for 289,060 | 293,500 for 207,501 |
| Accepted with a planet in them | 16: got 25,060 for 59,702 | 4: got 5,690 for 6,516 |
| Planets given by the one who accepts, of them below their worth | 11, 10 | 2, 0 |
| Empires that traded, and that lost by it | 120, 8 | 121, 5 |
| All their losses together | 15,935 AU | 2,616 AU |
| The largest losses | 10,681; 2,127; 1,862; 617; 471; 102 | 2,127; 192; 132; 102; 63 |

What is left is technologies between close friends, the 2,127 AU too: a technology is copied, so its giver still has it. By values worked out
anew (159's) the same seeds have losses of 42,036 AU in all without point 6 and 1,597 with it, the largest 25,374 and 1,088.

Computers sent no demand in either, as in the original, whose bounds for one they never meet.

**A beggar** that asks every empire each turn for its dearest technology in exchange for its cheapest, 4 games of 150 turns: 22 accepted
without the rules, 7 with them. In the same games the exchanges accepted for less than half fell from 8 to 1.

**Demands** for each empire's dearest technology, put to both rules in the same state with the same dice: 48 of 3,375 accepted by either. One
technology is worth little beside a gross product (about 2 points of 100), and what is accepted is a strong empire giving in to a weak
one. In two separate sets of 4 games with a person who demands each turn, 17 were accepted without the rules and 28 with them, and the
empire that lost most lost 1,195 and 3,338 AU. The same demands with the same dice were accepted alike, so the number is chance.

**The loss of 3,338 AU, traced** (`MOO3_TRACE=1`). It is the same empire in the same game both times, and all of it is single technologies it gave to
the one who demands: 15 with the rules, 8 without, none in an exchange. It refused each by the roll, and then gave in by the original's rule for a
strong empire asked by a weak one: the demander was placed 8th, this empire 1st in the game with the rules and 3rd in the one without, so the
chance was 5 against 3 parts (14% against 8% at turn 140). Every demand accepted in the 8 games, 28 and 17, came by that way.
Each asked for 0.1% to 0.4% of a gross product, so its size took next to nothing off the chance. No fault: the original's rule, in a game that
went better for that empire by chance.

Demands for planets are what the size is felt in.

**Large demands** (`how_large_demands_go`, 10 games, turns 50, 100 and 150, about 1,650 demands of each kind at each relation, 12 dice each). Share
accepted without and with the rules, and the relation at the end of the turn in which the demand is read, with them:

| Demand | At 0 | At 60 | At 120 | At 200 | Size | Relation after, from 0, 60, 120, 200 |
|---|---|---|---|---|---|---|
| The dearest technology | 1.3%, 1.3% | 2.5%, 2.1% | 8.6%, 8.5% | 28.3%, 27.9% | 2 | 14, 68, 121, 193 |
| A middling planet | 1.3%, 0% | 2.4%, 0% | 8.3%, 0.2% | 27.7%, 0.4% | 96 | -38, 37, 91, 162 |
| The dearest planet | 1.3%, 0% | 2.4%, 0% | 8.3%, 0% | 27.7%, 0% | 100 | -40, 36, 89, 160 |
| The three dearest things | 1.3%, 0% | 2.4%, 0% | 8.4%, 0.1% | 28.1%, 0.4% | 99 | -40, 36, 89, 160 |

There is little between a technology and a planet: a demand for the first is as good as free, and for the second as good as hopeless. Money cannot be
demanded in the game.

**Can a close friend be stripped?** (`what_a_friend_gives_away`, 4 games, 9 pairs of empires, 60 turns from turn 80.) A person offers one friend
every turn the greediest swap that friend may accept at all: up to three of its dearest things for what costs the person least. Technologies are
copied, so only planets can be taken away. All 9 friends together had 101 planets and a gross product of 244,199 at first:

| Relation | Goods | Rules | Swaps taken | Friend got for what it gave (AU) | Planets given | Planets at the end | Product at the end |
|---|---|---|---|---|---|---|---|
| held at 200 | all | without | 88 of 329 | 25,030 for 4,199,935 | 155 | 18 | 88,243 |
| held at 200 | all | with | 80 of 344 | 40,998 for 106,814 | 58 | 131 | 807,429 |
| 200, then left alone | all | without | 50 of 391 | 13,884 for 3,340,760 | 98 | 68 | 279,082 |
| 200, then left alone | all | with | 34 of 440 | 17,271 for 33,181 | 11 | 153 | 834,975 |
| 120, then left alone | all | without | 27 of 452 | 8,585 for 2,277,974 | 57 | 96 | 497,149 |
| 120, then left alone | all | with | 24 of 462 | 14,958 for 26,772 | 10 | 162 | 830,045 |
| held at 200 | technologies | without | 87 of 323 | 24,204 for 43,798 | 0 | 166 | 859,232 |
| held at 200 | technologies | with | 76 of 253 | 31,268 for 34,065 | 0 | 164 | 856,813 |

* By the original's rule a friend can be stripped of nearly everything. With the rules it cannot, and it goes on growing.
* **A way to profit is left.** Who keeps a friend at the top of the scale gets about one of its planets in 9 turns, for technologies
  worth two fifths of it. In the worst of the 9 cases a small friend went from 11 planets to 2. Left alone the relation falls to about 95 in the
  60 turns, and it is one planet in 50. Holding 200 was forced here; what it costs to do so in play was not measured.
* **Point 6 closes most of it.** The same test by the rules of 160, where the 9 friends have 112 planets at first:

| Relation, all goods | Point 6 | Swaps taken | Friend got for what it gave (AU) | Planets given | Planets at the end |
|---|---|---|---|---|---|
| held at 200 | without | 88 of 318 | 42,700 for 87,693 | 49 | 132 |
| held at 200 | with | 82 of 282 | 36,745 for 31,471 | 18 | 156 |
| 200, then left alone | without | 38 of 455 | 22,034 for 35,019 | 24 | 154 |
| 200, then left alone | with | 47 of 383 | 20,586 for 17,247 | 13 | 165 |
| 120, then left alone | without | 24 of 440 | 12,057 for 17,473 | 12 | 171 |
| 120, then left alone | with | 31 of 406 | 15,363 for 14,294 | 7 | 164 |

  A friend still sells planets, now for at least what they are worth. No friend ends below 7 planets, where one had 5.
* Promises were used 3 times of all 80 and are no way around the rule.

**What changed by this.** The help for a generous offer was first half of each percent, 50 at most. Then 60% of exchanges were accepted,
against 23% without the rules, and trade tripled. At a quarter and 25 it is 34% against 22%.
