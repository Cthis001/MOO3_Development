# Plan: an empire that breaks away has what its technologies give (row 10.32)

Bug 130 of [`original-bugs.md`](../original-bugs.md), chosen for 1.3 by cthis (2026-12-31). Games of 1.3 only: the original's
games and every older save play as before, with the same dice and the same hash.

## Today

A planet that breaks away and has no empire of its people near founds one (`GameState::found_empire`, `0x4adbf0`). The new empire
gets a copy of its old one's research: fields, projects and what is known. What finishing a technology adds to an empire's own
list of effects (the end of `0x55ec90`) is not copied, and nothing adds it later, for a known technology is never finished again.

| What a technology gives | Today | In 1.3 |
|---|---|---|
| Effects on the empire: every figure of an `Achieve` technology but its price (`ReseaEff`, `ManuConv`, `OverProd`, `OverRsch`, `HFofGovt`, `MnMaxPop`, `mPopGrow`, spy values), and the `Global_Tags` of the others | none | all, of every technology known |
| Ships, buildings, hull sizes | there: they ask what is known | the same |
| Ground equipment | there in the port, which asks what is known (`Research::gear`). The original keeps the best row by itself and does not copy it | the same as the port today |
| Kinds of ship part the AI has not redesigned for (`refits`) | copied with the designs | the same: the designs come along, so nothing is new |

## The rule in 1.3

The list is made anew from what the new empire knows, in the order of the technology table, by the same rule as when a technology
is finished (of two `=` figures with one tag the better is kept). Not copied from the old empire's list: that one may be empty
itself, when the old empire broke away in an earlier build's 1.3 game.

**The five Antaran technologies.** The original sets them to state 0, not known, for an empire that leaves the New Orions (`0x55d3c0`
with state 0, in `0x4adbf0`). The notes had it that such an empire gets them, and the port lets it keep them. In 1.3 it does not
have them, so they give nothing. An original game keeps them as it does today (a lead, not this row's).

No dice are drawn for any of this. A planet that joins an empire of its people brings nothing, as before. An empire that broke
away in a 1.3 game before this build stays as it is: the rule is about founding.

## Steps

1. Tests first (`crates/moo3-sim/tests/breakaway_technologies.rs`): both versions, the rule before, what comes of it in
   research, `=` figures, an old empire with an empty list, the New Orions.
2. `PastRules::breakaways_lack_effects` for 1.3 games of protocols 145 to 154, and `GameState::breakaways_have_effects`, which asks
   it with the edition.
3. Protocol 155 (154 is another thread's and merges first), a planet that breaks away in the kept 1.3 game, its two kept saves and
   the lines in `past-battles.txt` and `past-ruins.txt`.
4. Plan row, bug row, `breakaway.md`, `save-format.md`, handoff.
5. Before the merge, when it is this thread's turn: the older saves, parity, and the client's planet screen tests.
