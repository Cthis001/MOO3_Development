# Plan: bombed, half-taken and orphaned planets in 1.3 (row 10.31)

Bugs 167, 168, 214, 219 and 231 of [`original-bugs.md`](../original-bugs.md), chosen for 1.3 by cthis (2026-12-31). Games of
1.3 only: the original's games and every older save play as before, with the same dice, the same hash and the same stored
state.

## The rules in 1.3

| Bug | The original | 1.3 |
|---|---|---|
| 219 | A bombed planet counts its five turns down only while an empire owns it. Emptied, it never does, and no migrants come back | Every planet counts down. Migrants choose it again on the turn the count reaches 0 |
| 214 | With an invader on its first region a planet does not revolt, is not lost when nobody lives there, and stays a migration target when full | The check goes on to those three, unless one empire holds every region: then it is that empire's, as before |
| 231 | A destroyed area, seat or region building still gives its share when the empires' areas are next added up | It is gone at once |
| 168 | A dead empire keeps the regions it holds on others' planets where none of its troops stands | They go back with or without troops, at Unrest2 as where its troops stood |
| 167 | Regions settled over stay on their old empire's list and keep the star open to it | They come off the list |

## Choices where the original gives no answer

* **A. A dead empire's regions on planets nobody owns go too** (168). The bug speaks of others' planets. But a region left in a
  dead empire's name on a free planet closes the star to everybody, as nobody has a treaty with it. Where its troops stood the
  original frees those as well. The people stay, as natives.
* **B. Nothing is marked destroyed in 1.3** (231), so all that asks about the marks sees the planet as it stands. The governor may
  order a lost building or area again at once, not a turn later. What revolts, events and spies destroy carries the same mark and
  goes the same way.
* **C. An invader's region counts as it does on any other region** (214), as the original has it there: its people count for whether
  anybody lives on the planet, and a planet with calm people on it does not revolt. When the planet is lost the invader's force
  goes back to its pool.
* **D. Old claims go altogether** (167): they also gave their old empire sight of the star, the research of the lost region, and a
  place among those who are there for contact, colony ships and computer plans. A 1.3 game begun on an earlier build, or from
  one of the original's saves, drops its old claims and marks at the start of its next turn.

## Who reads these

Migration, routes (the star map's too), sight, contact, colony ships, computer plans, the governor, the planet screen and next turn's
figures all read the planets and the lists themselves. None repeats a rule changed here, so they follow.

## Steps

1. Tests first (`crates/moo3-sim/tests/recovering_planets.rs`): one start played by both versions for each bug, and a 1.3 game of the build
   before, which must be the original's.
2. `GameState::planets_recover` asks the edition and `PastRules::planets_never_recover`, which is for 1.3 games of protocols 145 to 165.
   One field for all five: they come in one build.
3. Protocol 166, its two kept saves and the lines in `past-battles.txt` and `past-ruins.txt`, once those before it are on main.
4. The older saves, parity and the client's planet screen tests.
5. Bug rows, plan row, the reverse-engineering notes, `save-format.md`, handoff.
