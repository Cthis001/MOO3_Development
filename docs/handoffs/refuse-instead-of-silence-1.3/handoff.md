# Handoff: an empire that finds nothing to ask for refuses in 1.3 (row 10.50), 2027-01-01

## What this thread did

[Plan, with the figures](../../plans/refuse-instead-of-silence-1.3.md). Network protocol 168, PR 917.

* In a game of 1.3 a computer empire whose reply roll says counter-offer, and that finds nothing in its price range to ask for, refuses
  (`answer_messages` in `crates/moo3-sim/src/ai.rs`). Before, it gave no order and the sender heard nothing (bug 236).
* It holds for peace, treaties, trade agreements, demands and exchanges. It draws no dice, and the chance that a much stronger empire takes
  a refusal back is not asked.
* A rolled "no answer" and an offer put off a turn stay. A game of the original's is as it was. Older 1.3 games load by
  `PastRules::silent_without_counter`.

## Figures

The same 5,256 readings of a proposal (six games, 200 turns, four sets of dice), before and after:

| | Accepted | Refused | Counter-offer | Put off | "No answer" rolled | No order at all |
|---|---|---|---|---|---|---|
| Before | 3,685 | 876 | 37 | 218 | 211 | 229 |
| After | 3,685 | 1,105 | 37 | 218 | 211 | 0 |

`what_gets_no_answer` in `crates/moo3-sim/tests/trade_values.rs` makes them, in under two minutes; the command is in the plan. With `MOO3_AGAINST=167` the
games go on by the old rule, so the offers are those of before. No computer empire sent a demand in these games: the tests alone cover demands.

## For the next 1.3 threads

* **Ask `GameState::refuses_without_counter`.**
* **The kept 1.3 game** ends its name in "and a refusal" since 168, and its reply roll to a pact always says counter-offer, by rules changed for that game alone.
* **A test that takes a past rule by its place** (`all[3]` in `save.rs`) broke when three entries that only 1.3 asks stood in front. Find it by its field.

## Checks

One run on `d6794854` stands for protocols 166 to 168 (2027-01-01):

| Check | Result |
|---|---|
| 247 older saves, all of the original's rules | 247 load, each with the turn and state hash it had before these three rules |
| 77 older saves of 1.3 | 77 load |
| `driver.sh parity` | 6 of 6, every set of saves compared, no floor missed |
| `driver.sh saves-tests` | 46 pass |
| planet screen tests | 58 pass |

In Git Bash, from the root of the repository, with `MOO3_INSTALL_DIR="C:/GOG Games/Master of Orion 3"`:

```sh
bash C:/Users/c_thi/MOO3_RE/saves134/check.sh "$(pwd -W)" go      # 247 older saves of the original's rules
bash C:/Users/c_thi/MOO3_RE/saves134/check.sh "$(pwd -W)" go13    # 77 older saves of 1.3
.claude/skills/run-moo3/driver.sh parity
.claude/skills/run-moo3/driver.sh saves-tests
cargo test --release -p moo3-client planet_screen
```

**The 247 older saves hold no game of 1.3**, so they say nothing of a rule that only 1.3 asks. The second set is new: every different 1.3 save
found on cthis's PC, copied to `MOO3_RE/saves134/go13`, with the list `go13.txt` and, in `go13.tsv`, where each came from, the newest protocol it can be of, its
last turn and its state's hash.

## What QA can check

In a new game of 1.3, send computer empires offers and look **two turns after** each one: an offer is read in the turn it is sent, answered in
the next, and the answer shows the turn after that. More of them are refused than before. **Silence can still happen and is no bug**:
an empire can roll "no answer" (4% of the readings above), and an offer put off is answered a turn or more later.
In a game of the original's nothing changes.

## Left, as leads

* **Counter-offers are rare.** An empire that rolls one finds something to ask for in only 37 of 266 cases, nearly all of them exchanges, since
  the price must lie within a tenth of 2% to 8% of the sender's gross product. Nearly all such rolls are refusals now. Whether 1.3 should look wider is
  cthis's to choose; the original's price range is kept.
