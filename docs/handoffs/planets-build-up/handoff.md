# Handoff: why computer empires held fewer planets at turn 100 (row 7.4), 2026-12-30

## What this thread did

[Plan and outcome](../../plans/planets-build-up.md). Protocol 126.

* **Most of the gap was which games had been compared.** 22 games of the original at Hard, never used for this before, hold 12.4 planets a computer
  empire at turn 80 and 48 of the port's 12.2, with the same people, production and money. The ten Easy games behind the 12.9 at turn 100
  had lucky starts: played on from their own first turn the port reaches 12.5, in new galaxies 11.4.
* Three rules of colony ships differed and are the original's now: the first ones leave a turn later, a planet beside an unexplored star
  where somebody lives is worth less, and a ship weighs planets for the people aboard. They did not change how many planets are held.

## Left

* 0.4 to 0.6 of a planet an empire (3 to 5%) when the port plays on from the original's first turn. One turn from each save shows nothing beyond chance, so
  look again only with a new lead. One is the warships: about a tenth more in games played on, from turn 80.
* What [the thread on planets before](../planets-from-turn-100/handoff.md) lists under "Left" is dealt with, but for people a scout finds, who
  make a colony a turn later than in the original (rare).
* What [the thread before](../third-fleet-at-a-won-planet/handoff.md) lists under "Left" stands.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* **Compare new games with new games of the same difficulty, and count games, not empires.** Ten games are few: their galaxies alone moved the mean by a planet.
  Playing the original's own turn 1 on tells the two apart.
* The original's games `r1_3` to `r4_6` in `MOO3_RE/idle121/play/games` are Hard, to turn 81; `h1_4` to `h3_6` in `MOO3_RE/attacks115/orig8` are Easy.
  `MOO3_DIFFICULTY=2` makes `new_games` in `crates/moo3-sim/tests/planet_compare.rs` play Hard.
* The race on a colony ship is in the original's saves and in `Ship::people`. Do not ask the empire's own.
* A new field read from the original's saves also needs its old rule in `GameState::from_original_by`: 13 older saves begun from such a save were refused
  until it had one. No test on GitHub shows this; load such saves on this PC (`ruins122/loadall.rs`).
* Output, probes and scripts are in `MOO3_RE/buildup124`: `luck.py` and `luck2.py` compare the games, `cmp3.py` the picks, `probes/` the tests.
