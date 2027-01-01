# An empire that finds nothing to ask for refuses, in 1.3 (row 10.50)

Chosen by cthis on 2027-01-01 (bug 236 of [original-bugs.md](../original-bugs.md)). Cause and place in the code:
[handoff of the fair trades](../handoffs/fair-trades-1.3/handoff.md), "An offer that gets no answer".

## The rule

In a game of 1.3, a computer empire whose reply roll says counter-offer, and that finds nothing in its price range to ask for, refuses, with the
emphasis it rolled. Before, it gave no order and the sender heard nothing.

* It holds for every proposal that reaches the branch: peace, treaties, trade agreements, demands and exchanges.
* It draws no dice, and the chance that a strong or weak empire changes its answer (by rank) is not asked, as for an unfair swap that is refused.
* A rolled "no answer" and an offer put off for a turn stay. A game of the original's stays as it is: same dice, hashes and saves.
* `GameState::refuses_without_counter` asks the edition and `PastRules::silent_without_counter`, by which older 1.3 games load. Protocol 168.

## Steps

1. Measure before, with `what_gets_no_answer` in `crates/moo3-sim/tests/trade_values.rs`.
2. Tests that fail, in `crates/moo3-sim/tests/fair_trades.rs` and `crates/moo3-net/tests/saves.rs`; then the rule.
3. `PastRules` entry, protocol 168, kept saves and the new lines of `past-battles.txt` and `past-ruins.txt`.
4. Measure after: the same offers with the same dice.
5. Plan row, bug row, fmt, clippy, draft pull request.

The older saves, parity, the original-save tests and the planet screen tests ran once for protocols 166 to 168, on `d6794854`: all pass
([handoff](../handoffs/refuse-instead-of-silence-1.3/handoff.md), "Checks").

## Figures

`what_gets_no_answer`: six new games of 1.3 with seven computer empires, 200 turns, Small Cluster. Every proposal one of them reads
(gifts and pronouncements left out) is answered with four sets of dice. In each cell: before, then after. The offers and dice are the same
(the games after go on by the old rule, `MOO3_AGAINST=167`), so the difference is the rule's own. A proposal put off is counted each time it is read.

| Relation | Read | Accepted | Refused | Counter-offer | Put off | "No answer" rolled | No order at all |
|---|---|---|---|---|---|---|---|
| below 0 | 140 | 116, 116 | 8, 16 | 1, 1 | 4, 4 | 3, 3 | 8, 0 |
| 0 to 59 | 1,364 | 1,047, 1,047 | 170, 220 | 2, 2 | 49, 49 | 46, 46 | 50, 0 |
| 60 to 119 | 1,100 | 682, 682 | 274, 318 | 0, 0 | 46, 46 | 54, 54 | 44, 0 |
| 120 and above | 2,652 | 1,840, 1,840 | 424, 551 | 34, 34 | 119, 119 | 108, 108 | 127, 0 |
| **All** | 5,256 | 3,685, 3,685 | 876, 1,105 | 37, 37 | 218, 218 | 211, 211 | 229, 0 |

By kind, orders missing before: peace 25 of 256, treaties 81 of 1,292, trade agreements 38 of 2,672, exchanges 85 of 1,036. No computer empire
demanded anything in these games, so demands are covered by the tests alone.

* Every missing order is now a refusal, and nothing else moves: 440 of 5,256 went unanswered (8.4%), now 211 (4.0%), all of them rolled.
* When the roll says counter-offer, an empire finds something to ask for in only 37 of 266 cases.
* Played on by the new rule, the same seeds give 4,912 readings: 3,512 accepted, 994 refused, 29 countered, 194 put off, 183 "no answer", none
  without an order. The games part after the first refusal, so these compare with the table only roughly.

```sh
export MOO3_INSTALL_DIR="C:/GOG Games/Master of Orion 3"
MOO3_AGAINST=167 MOO3_GAMES=6 MOO3_TURNS=200 MOO3_DICE=4 cargo test -p moo3-sim --release --test trade_values -- \
  --ignored --nocapture what_gets_no_answer
```
