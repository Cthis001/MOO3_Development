# Plan: expeditions from a black hole arrive in 1.3 (row 10.27)

Bug 163 of [`original-bugs.md`](../original-bugs.md), chosen for 1.3 by cthis (2026-12-31). Games of 1.3 only: the original's
games and every older save play as before, with the same dice and the same hash.

## Today

An Antaran expedition counts down the turns to the nearest black hole, or to the star farthest from Orion when that is sooner
(`travel::expedition_turns`). Each turn takes 1 off, and it arrives when exactly 0 is left. Sent from the black hole itself it
starts at 0, goes to -1 and never arrives. The farthest star is the same case: sent from there the way is 0 turns long too.

## The rule in 1.3

The countdown is at least 1, so such an expedition arrives as the turn it is sent in is played, like one of an empire whose
`TransDim` is 1. No dice are drawn for the countdown in either version.

Where the countdown is made, read or shown:

| Place | What it needs |
|---|---|
| `GameState::send_expedition`: the order for a task force (`SendExpedition`) and the one that forms it (`FormExpedition`), which a person's DEPLOY EXPEDITION and the computer empires both give | the rule goes here, once |
| `antarans::after`, each turn | nothing: 1 comes to 0 |
| The original's saves (`original.rs`) | nothing: they begin games of the original's version |
| The Victory screen's table | nothing: it lists expeditions by phase and never shows the countdown |
| A recall | there is no such order |

Expeditions that a 1.3 game of an earlier build has lost already stay lost: the rule is about sending.

## Steps

1. Tests first (`crates/moo3-sim/tests/black_hole_expeditions.rs`): both orders and a computer's own, from a black hole, from the farthest
   star and from every other, in both versions; the rule before.
2. `PastRules::expeditions_may_start_at_zero` for 1.3 games of protocols 145 to 152, and `GameState::expeditions_arrive`, which
   asks it with the edition.
3. Protocol 153, an expedition from a black hole in the kept 1.3 game, its two kept saves and the lines in `past-battles.txt` and
   `past-ruins.txt`.
4. Plan row, bug row, `antarans.md`, `save-format.md`, handoff.
5. Before the merge: the whole test suite, the older saves, parity, and the client's planet screen tests.
