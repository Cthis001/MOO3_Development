# Handoff: landings follow fair rules in 1.3 (row 10.29), part 1, 2027-01-02

[Plan](../../plans/fair-landings-1.3.md). The client only: no protocol number, no new kept save. The original's games play as before.

* **GROUND FORCES** counts only units of the force's own type for the minimum at its core (bug 69; `ground::formation_rules` takes `own_type`).
* **CEDE ALL** in the bombardment phase leaves committed planets alone (bug 106; `Orbital::cede_all`).

Part 2 is the other five bugs, which change the turn (protocol 179), in its own pull request.

## Checked

Tests with made-up rules, in both versions. Not seen on a screen with the original's files.

## QA, in a 1.3 game and the same in an Original game

1. GROUND FORCES at a planet, with infantry and armor in the reserves: TYPE Infantry, AUTO-BUILD. Take infantry out until fewer are
   left than the first line asks for, and put armor in so that the total is enough. 1.3: the first line is red and ACCEPT grey.
   Original: black, and ACCEPT works. Put the infantry back: both accept.
2. Win the assaults of two planets in one turn. In the BOMBARDMENT PHASE commit the first on AI Control and note its buildings and
   people, then press CEDE CONTROL AND COMMIT ALL. 1.3: on the next turn the first planet is as noted. Original: it was
   attacked once more. The same with the first on Control Combat, one BOMBARD PLANET and DONE.
