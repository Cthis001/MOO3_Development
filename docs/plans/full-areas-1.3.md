# Plan: fully built economy areas count for what a planet is worth (row 10.49)

Bug 233 of [`original-bugs.md`](../original-bugs.md), chosen for 1.3 by cthis (2027-01-01), who knows that computers will then
choose some targets differently. Games of 1.3 only: the original's games and every older save play as before, with the same
dice and the same hash.

## Today

A planet's value has a part for economy areas up to date (`0x6a6cf0`, [`planet-value-areas.md`](planet-value-areas.md)). It is
always 0, in both versions, because an area's own cost is added up by the wrong routine.

## The rule in 1.3

When every region of a planet has both its general areas built, each area that holds every building of its kind the owner knows
adds **1 point**. An area that misses one adds nothing. The port did this in both versions until protocol 149.

**It is 1 point an area, not 350.** The original divides what the area cost by what every known building of its kind costs, drops
the fraction and adds that up. 350 is only the most the sum may come to, and no planet has so many areas. The other parts of the
value come to 650 at most (people 200, land 300, defence 150).

Two limits of the rule as it is, both the original's: an area of a kind the owner knows no building for adds nothing, and an area
that holds dear buildings its owner does not know may pass without one it does.

## What changes in play

Every reader gets the value through `planet_value::Valuer`, or as the turn kept it (`Standing::worth`), so all of them change together:

| Reader | What a higher value does |
|---|---|
| `battle_missions::target` (the value kept) | The planet a side would assault is drawn by value times regions: a little likelier |
| `military_ai::garrison` | More threatened, so it asks for more troops, and is drawn a little sooner |
| `military_ai::Threatened` | Order in which threatened systems are defended |
| `capital::candidate` | A lost capital moves to the better planet; a border planet over 250 is no longer marked down |
| `GameState::grant_planets`, `labour_facts`, `planet_classes` | Who gets grants and forced labourers, and a planet's class |
| `exchange::planets` | Over 200 a planet is dear: its owner asks 3 times its value more, and never offers it |
| `breakaway::conquer`, `ground.rs`, `destroy.rs` | What a lost planet counts for in the war loss |
| Client: `kept_value` | The ring round a planet's picture, a step for each 50 points |

Which **star** a computer's fleet goes to is not among them: no value is read there. So the direct effect on attacks is the choice of
planet within a system, and the rest comes by way of troops, grants and relations.

## Steps

1. Tests first (`crates/moo3-sim/tests/full_areas.rs`, and one in `crates/moo3-net/tests/saves.rs`), seen to fail.
2. `PastRules::full_areas_idle` for 1.3 games of protocols 150 to 157, and `GameState::full_areas_count`, which asks it with the edition.
3. Protocol 158 (157 is another thread's and merges first), a planet with full areas in the kept 1.3 game, its two kept saves and
   the lines in `past-battles.txt` and `past-ruins.txt`.
4. Measure how much the rule changes what computers attack (below).
5. Bug row, plan row, `ai.md`, `save-format.md`, handoff.
6. Before the merge: the older saves, parity, and the client's planet screen tests.
