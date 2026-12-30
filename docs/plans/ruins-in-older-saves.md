# Plan: older saves with destroyed buildings load again (row 7.1)

2026-12-30. Turns 88, 89 and 90 of one game (`MOO3_RE/revolt90/saves`) load in 366b56f0 and not in 99c93d67: "turn 80 came out
397b77bff4d32fb6, the save says 02f3a392bb03116c".

## Steps

1. Play the save turn by turn in both builds and find the set of older rules by which 366b56f0 gets turn 80.
2. Find which of PRs 823, 825 and 827 changed what that set gives, and mend the old rule, not the check.
3. Keep what 366b56f0 makes of such turns, by every build's rules, in a test, and see it fail on the code before the mend.
4. Load every different port save on this PC; try what is refused in 366b56f0 too.

## What was wrong

* 366b56f0 gets turns 55 to 85 by the rules numbered 15 in `past-battles.txt`. By them planets build after the battles
  (`spends_after_battles`, until protocol 68).
* PR 823 (protocol 117) made what is destroyed on a planet count until the planet's next turn (`Planet::ruins`). For the rules before,
  it cleared the ruins after the orders and at the end of the turn. In between, a planet that builds after the battles saw them: an
  area just lost still took its room, and a building just lost was not to be built again.
* The kept games missed it: in none of them was a building lost on a planet that was building something it mattered to.

## What changed

* By `PastRules::ruins_go_at_once` nothing leaves a ruin at all: battles, bombardments, revolts and events tell
  `planet_buildings::collateral` so. Ruins that a turn by later rules left are cleared as the turn starts.
* `past-ruins.txt` and `what_was_destroyed_counts_as_in_every_earlier_build`. 366b56f0 wrote the lines of its 74 sets of rules, 99c93d67's code
  the next three. The code before the mend gets the 39 oldest wrong.

## Checked

On this PC, saves only read: turns 88, 89 and 90 come out as saved, every turn. Of 579 different port saves in `MOO3_RE`, QA's folder and
`dist`, 159 cover all the rest, which are earlier turns of the same games; 146 of those open. The other 13: six are files of tests on made-up rules, and 366b56f0
refuses the other seven too. No parity figure is under its floor.
