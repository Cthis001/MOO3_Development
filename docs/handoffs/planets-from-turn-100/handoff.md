# Handoff: how many planets computer empires hold (row 7.4), 2026-12-30

## What this thread did

[Plan and outcome](../../plans/planets-from-turn-100.md). Protocol 123 (122 is unused). Four rules differed and are the original's now:

* A task force wiped out in the turn's battle keeps no colony ship from landing at its star.
* Whether a region may farm goes by the people who live there, not by the planet's owner.
* A colony ship that has landed blockades nobody whose empire comes after its owner's: empires take their whole turns in order.
* For a colony ship's choice a star is inside its empire only when its lanes are enclosed by the empire's systems, not as soon as they are known.

**The gap is not closed.** New games still have 11.7 planets a computer empire at turn 100 against 12.9; the original's own games played on have 12.3.
Single turns from all the original's saves now agree within chance: 1,912 planets gained against 1,942, 169 lost against 168.

## Left

* What builds up over 100 turns to about half a planet an empire, though single turns agree. In this order:
  1. **Play on for 5, 10 and 20 turns instead of 1**, from each of the original's saves of turns 40 to 100, and see how soon the planets fall
     behind and by which cause. `played_on` does it: `MOO3_FROM`, `MOO3_TURNS`, `MOO3_DICE` and `MOO3_COMPARE_DIR` (its first lines and columns say what
     it prints). One turn cannot show what an empire carries over: ships queued, money, planets it has scouted.
  2. **The free planets an empire knows and leaves.** At turn 100 ours know 22.8 (played on) against 17.6, though they have as many free colony ships
     (1.7 against 1.8). Column `free_known`; `col_sent` and `q_colony` show whether too few are ordered or sent.
  3. **First colonies at a new star**, the only gain still short in single turns (379 against 390, z -2.7). Column `g_new_star`; `ns.txt` lists the cases and
     `probes/zz_miss.rs` prints the ships and people of any of them.
* People a scout finds make their planet a colony a turn later than in the original (rare).
* What [this earlier thread](../idle-fleets-at-home/handoff.md) lists under "Left" stands, but for its line on fewer planets.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* From turn 111 on `h3_1`, and from 108 on `h3_2`, hold another game's saves.
* How often a colony ship has failed to land is not in the original's saves, so one turn from a save runs a turn behind there. `one_turn` in
  `crates/moo3-sim/tests/planet_compare.rs` corrects for it.
* Empire 1 of those games is a person under auto-run. Played one turn from a save it gets no orders: leave it out.
* Growth of people has a step of 2% by dice. Listing only the cases where the original has more makes it look like a rule.
* Output, probes and scripts are in `MOO3_RE/planets120`. The measuring test is `crates/moo3-sim/tests/planet_compare.rs` (`one_turn`, `played_on`,
  `new_games`); `ot.py`, `prD.py` and `ntD.py` there make the tables of the three from their output. Leave the PC free of builds meanwhile.
