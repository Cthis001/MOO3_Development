# Handoff: a planet won while a third empire's fleet is there (row 8.2), 2026-12-30

## What this thread did

[Plan and outcome](../../plans/third-fleet-at-a-won-planet.md). **No fault of ours: the original does the same.** No rule changed, so no new
protocol (127 is free). Only notes and a test were added.

* While a third empire's fleet is in the system and the battle with it is called off ("NO COMBAT"), a won planet is neither bombarded nor
  landed on, in both games (original bug 108). The SitRep still tells of the won attack.
* A fleet lost in a star's first battle still wins the second at once when the planet has no bases, and the SitRep says so (original bug
  220). Nothing happens to the planet.
* What a player can do: pick Intercept against the third fleet and win, or wait until it leaves.

## Checked

* QA's saves of turns 97 to 115 on main c453f784: the battle with the Gathaag is called off and Phoelix V is not attacked. With that fleet
  taken out and nothing else changed, the planet is bombarded.
* The original's code (`0x4758f0`, `0x475ec0`, `0x475f10`, `0x467680`) and its own saves: 210 with a won attack, and the planet is left alone
  whenever another battle at the star was not won, twice with one called off.
* New test `a_third_empires_fleet_keeps_a_won_planet_from_attack` (`crates/moo3-sim/tests/systems.rs`).

## Left

* From the same QA report, not looked into: the bombardment screen says 0 defending troops where the ground combat screen shows 8 units; a corps of
  strength 86 lost to 48; a planet without people kept 4 to 5 defending units. None is compared with the original yet.
* What [the thread before](../treaty-partners-ceded-battles/handoff.md) lists under "Left" stands.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* The original's saves keep the player's SitRep, with the kind of each line and its star or planet. That settles what the original does without
  running it: `MOO3_RE/third127/zz_rep.rs` lists every line of 6,800 saves in a minute, `tally.py` counts by star.
* Some folders of `MOO3_RE` hold the same games twice (`whole92/games115` and `attacks115/orig8`).
* `zz_third.rs` there replays a port save and prints a star's battles, with and without the third fleet.
