# Plan: sanctions, embargoes and open borders change trade in 1.3 (row 10.21)

cthis chose bugs 63, 98, 99 and 184 of [original-bugs.md](../original-bugs.md) for 1.3 on 2026-12-31. How the original does it:
[diplomacy.md](../reverse-engineering/diplomacy.md), "What intelligence and open borders do", pass 49 and pass 184. A game of the original's keeps
all of that. Network protocol 169, `PastRules::sanctions_spare_trade`, asked by `GameState::sanctions_act`.

Each figure is marked **(original)** when it stands in the original's tables or code, **(ours)** when it is our own choice.

## The rules

1. **One share for a pair** (`Relation::trade_share`): 1, times 0.6 for sanctions, 0.1 for an embargo and 1.3 for an open border **(original)**. It counts
   for the pair's economic agreement and for the trade between their spaceports (bug 99).
   * It is worked out from what is in force when planets trade, so a pronouncement counts from the turn after it is read, for both.
   * It multiplies what the other empire's ports would buy, **before the square root**, as the original's code does **(original)**. Where
     only such ports are in reach, sanctions leave 77% of the trade, an embargo 32% and an open border 114%. Trade with one's own
     ports and with other empires is added under the same root, so the fall is smaller there.
   * It holds for both empires' ports, whoever pronounced it. When each has sanctions on the other they multiply (0.36) **(original)**.
2. **An open border** counts whichever agreement is older, as long as there is an economic one (bug 98). It raises the spaceports' trade too: the
   original's multiplier is one for both. It opens no border.
3. **The promise to end** an embargo or sanctions is offered by the empire that has them and ends them (bug 63). Worth and weight as
   in the original's tables.
4. **Raising sanctions to an embargo** has its own row's figures: -30 on each core reaction, not -70 (bug 184).
5. **Each punishment counts once, and ends (ours).** The original keeps the message that raised the sanctions beside the embargo it makes. So a raised
   embargo leaves 1% of an agreement, not 10%, costs the relation twice a turn, and both go on for good after the embargo
   has ended. Without this, promise 3 would end nothing for a raised embargo. In 1.3 an empire's flags say what is in force, and its
   newest such message alone counts. This also puts right 1.3 games begun earlier.

Not done: the sheet's note on an embargo, "Ends all Trade and Research Agreements", which the original never does and the row does not ask for.
Computer empires know nothing of the new effect: their choices go by the same checks and weights.

## Steps

1. Tests that fail, then the rule (`crates/moo3-sim/src/diplomacy.rs`, `exchange.rs`, `state.rs`; tests there and in `tests/sanctions.rs`).
2. A measuring tool (`tests/sanction_games.rs`): games of 1.3 with seven computer empires, each played by the old and the new rule.
3. Protocol 169, one `PastRules` entry, kept saves, the lines of `past-battles.txt` and `past-ruins.txt`.
4. Measure, write the figures here. Plan row, bug rows, draft pull request, handoff.
5. After the coordinator's word: the older saves with the set of 1.3 games, parity, then merge with a merge commit.
