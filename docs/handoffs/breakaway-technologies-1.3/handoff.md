# Handoff: an empire that breaks away has what its technologies give in 1.3 (row 10.32), 2026-12-31

## What this thread did

[Plan](../../plans/breakaway-technologies-1.3.md), with what a technology gives and which of it was missing. Network protocol 155.

* In a game of 1.3 the empire a planet founds as it breaks away has the effects of every technology it knows
  (`GameState::found_empire`, `projects::effects_of_known`). They are worked out anew, not copied from the old empire.
* The five Antaran technologies stay with the New Orions: an empire from them does not know them in 1.3. The original does the
  same; our notes had read its call the wrong way round.
* A game of the original's is as it was. 1.3 games begun on protocol 145 to 154 load by `PastRules::breakaways_lack_effects`. An empire
  that broke away in one of them before stays without the effects.

## For the next 1.3 threads

* The kept 1.3 game has one more empire after turn 1, which breaks away from the last one (`rebel` in `crates/moo3-net/tests/saves.rs`).
  Only one region there has people: each region has its own chance to calm down before the planet is asked.
* What a planet makes in the turn it breaks away was made by the old empire and counts for the new one a turn later, so a test
  of the new empire's figures has to play two turns on.

## Left, as leads

* In an original game the port lets an empire from the New Orions keep the five Antaran technologies. The original sets them to
  not known (`0x55d3c0` with state 0, in `0x4adbf0`). A parity fault of its own: it needs a protocol number and a past rule.
* In the original such an empire's ground equipment starts at the lowest rows too (the record at the empire's `+0x2d4` is not
  copied). The port reads it off what is known, in both versions.
