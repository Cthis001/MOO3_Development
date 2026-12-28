# Handoff: how task forces find their places in a space battle (row 8.1), 2026-12-28

Status lives in [`docs/project-plan.md`](../../project-plan.md). What the root
[`handoff.md`](../../../handoff.md) and the handoffs it names list under "Left" still stands.

## What this thread did

[Plan and measurements](../../plans/8.1-ships-ways.md). QA: at Tania, with the enemy starting in the east (south-west on the
screen), our fleet was gone five seconds sooner than in the original. Two causes:

* **By the rules it fell a second or so too soon.** The original gives attackers new places at their target about every
  five seconds, lets them make for one beside it, sends task forces round each other, and turns whoever moves first at
  once. The port does so now: `moo3_sim::battle_ways`, `battle::attack`, network protocol 80, saves of earlier
  builds keep the old rules (`PastRules::forces_keep_places`). Our fleet lasts 33.8 seconds on average, 32.9 before; the original's
  recording says 34.1.
* **On the screen it went two to four seconds too soon.** The original keeps a lost task force's outline until its last
  wreck and the last shot at it have burnt out. The port took it away with the last ship; now it stays as long
  (`View::burning`). Drawing only.

From the other seven sides our fleet lasts as long as before, give or take two seconds, which the original's
recordings and QA's battles allow. `driver.sh parity`: no figure fell. `battle_compare` (longrun, 8 dice): 1122 of 1461 stars
have the right ships, 1118 by the rules before.

## Left

* Not looked at in a running window; the outline is tested by the clock alone.
* QA counted 769 to 817 beams in these battles of the original and 575 in the port. With the fleet lasting longer there are
  more; not counted anew.
* The enemy loses about 3 of 180 ships on average over all sides (0 from the east) where the original's recordings mostly have 0. The
  same as before.
* What a person orders, cover and orbitals still go round planets by the older, simpler rule (`Map::steer`).

## Traps

* `MOO3_RE/sw83`: `run96.sh` runs the probe (`probe_example/tac_probe.rs`, put it in `crates/moo3-net/examples`) over 96 dice
  in half a minute; `../tmp_ends.py` prints the ends by starting side; `gw.py` prints the goals and ways the original's task forces had.
* A heading in the original is not brought back into the circle. Compare raw numbers: a battle starts with 31937.
* A wrong sum put the places beside a target on the target itself, and the figures at Tania hardly moved. Only the test against
  a recorded goal showed it.
* `MOO3_BATTLE_LAST=1` in `battle_compare` now means the rules until protocol 79.
