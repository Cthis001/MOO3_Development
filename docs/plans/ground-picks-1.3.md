# Plan: ground combat picks count in 1.3 (row 10.15)

Bug 56 of [`original-bugs.md`](../original-bugs.md), chosen for 1.3 by cthis (2026-12-31). Games of 1.3 only: the original's
games and every older save play as before, with the same dice and the same hash.

## Today

A ground unit's `RaceTrait` row (0 to 9) is the first `GndCombt` of its people's race record. That is always the race's own: 3 for
every race a player can choose. The picks that add to it stand after it and are never read. They are in three tables:
Accuracy, Reflexes and Toughness, each +2, +1, 0 or -1.

## The rule in 1.3

The row is the race's own `GndCombt` with its picks' added. With the shipped tables no race leaves the table's ten rows:

| Race | Own | Picks | 1.3 |
|---|---|---|---|
| Ithkul | 3 | +5 | 8 |
| Sakkra, Grendarl | 3 | +4 | 7 |
| Meklar, Cynoid | 3 | +3 | 6 |
| Evon | 3 | +2 | 5 |
| Raas, Tachdi | 3 | +1 | 4 |
| Silicoid, Klackon | 3 | 0 | 3 |
| Human, Trilarian | 3 | -1 | 2 |
| Psilon, Eoladi | 3 | -2 | 1 |
| Nommo, Imsaeis | 3 | -3 | 0 |
| A race changed with CUSTOMIZE | 3 | -3 to +6 | 0 to 9 |
| Natives and the New Orions, who have no such picks | 3 to 9 | none | as now |

* **Whose picks.** Those of the empire the unit's people come from, as the original keeps them on that people's record
  (`0x6c9410`, `RaceRules::people`). So units raised from conquered people fight as those people do, whoever raises them, and
  natives by their own rating alone. Person, computer and a race with its default picks are alike.
* **When.** A unit takes its row when it is raised, as now: recruits when finished, militia when the planet is invaded. Units already
  there when a 1.3 game of an earlier build is carried on keep theirs.
* **Screens** read the unit's own row (`Trooper::rows` through `ground::base_stat`), as the battle does, and so do the computer's
  estimates. Nothing shows the rating by itself.

## Steps

1. Tests first (`crates/moo3-sim/tests/ground_picks.rs`): recruits and militia of a person's changed race, of a computer's with default picks, of
   conquered people and of natives, in both versions; the strength the scheduler shows; the rule before.
2. `PastRules::ground_picks_do_nothing` for 1.3 games of protocols 145 to 151, and `GameState::ground_picks_count`, which asks it with the
   edition.
3. `ground::race_trait`, `people_rows` and `recruits` are told whether picks count.
4. Protocol 152, its two kept saves and the lines in `past-battles.txt` and `past-ruins.txt`, once 150 and 151 are on main.
5. Plan row, bug row, `ground-combat.md`, `save-format.md`, handoff.
6. Before the merge: the older saves, parity, and the client's planet screen tests.
