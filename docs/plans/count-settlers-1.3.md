# Plan: ships sent are counted properly in 1.3 (row 10.26)

cthis chose bugs 31, 43, 153, 154, 155 and "Colony ships shun a planet for the wrong neighbour" of
[original-bugs.md](../original-bugs.md) for 1.3 on 2026-12-31. How the original does it: [ai.md](../reverse-engineering/ai.md), "Colony and
outpost targets", "Attacks" and "Settling new planets". A game of the original's keeps all six, with the same dice and hashes.
Network protocol 176, one entry, `PastRules::settlers_miscounted`, asked by `GameState::counts_settlers`.

## The rules in 1.3

1. **A colony target's percent is counted, not added up**: the empire's people there, its system ships told to settle there and its task
   forces on their way there, each time something is sent or ends and as every turn opens. It is the count the original makes when
   the planet goes on the list. So ships lost, ships that could not land and ships called back no longer count, and a migration target
   changes nothing (bugs 43, 154). It stops at 250 (bug 153).
2. **An outpost target opens again** when no outpost ship is on its way and nobody's outpost is there, system ships too. It is never closed
   by the count alone.
3. **A task force that got away from a battle** takes no order, so it is neither sent nor counted, and draws no target (bug 155).
4. **Transports at the star that warships there pick** stay in the count of troops bound for it, so only what is short is sent after
   them (bug 31). The loop that sends transports home (bug 232) never looked at them, and still does not.
5. **Beside a star it has not explored**, a computer empire counts a colony as a neighbour's when it has met the colony's owner.

## What the lists are for

Only a person's screens put planets on the two lists. A computer empire has them only when it plays on for a person. So points 1 to 3 change what
a person's military sends, and points 4 and 5 what computer empires do.

The military's own list (`Empire::settling`) is another: a planet it sent a system ship to stays taken until somebody owns it, even if
the ship was lost. That fault is not in the list cthis went through, so it stays as it is, as a lead.

## Steps

1. Tests that fail, then the rules (`targets.rs`, `ai.rs`, `settling.rs`, `military_ai.rs`, `state.rs`).
2. Protocol 176, one `PastRules` entry, the field in `in_a_turn`, kept saves, the lines of `past-battles.txt` and `past-ruins.txt`.
3. A measuring tool (`crates/moo3-sim/tests/settler_games.rs`): whole games from the same seeds by both rules and with other dice. Figures here.
4. Plan row, bug rows, `ai.md`, draft pull request, handoff.
5. After the coordinator's word: the older saves with the 1.3 set, parity, original-save and planet screen tests. Then, after its word again, the merge.
