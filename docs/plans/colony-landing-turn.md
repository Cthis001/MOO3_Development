# Plan: the turn a landing founds its colony (QA, `main73_checks\play30`)

QA on build 582bcf55, one new game of each (Grendarl, Hard, small galaxy, 5 computer empires):

| | Port, Eta Serpentis I | Original, Rosa III |
|---|---|---|
| Ordered | turn 26 | turn 27 |
| Landing line | turns 28 and 30 | turn 29 |
| Colony founded | turn 30 | turn 29 |

1. Read the ownership check (`0x69c8b0`) and the landing (`0x4627c0`) again.
2. Read QA's saves: the planets' climate classes, the colony ships, the orders.
3. Give the same order from each save in the port, with many dice.
4. Count in the original's saves how landings on poor planets end, for computer empires too.
5. Correct what differs, with a test; else write down why the two games look different.

## Outcome (2026-12-29)

**No fault. Both games follow one rule, and no turn rule changed.** A pod puts down 1.1 units of people on climate classes
0 to 3, then 0.8, 0.65, 0.5 and 0.35 on classes 4 to 7. A planet nobody owns goes to an empire at the ownership check once
a whole unit of its people lives there. Every ship that lands is told; equal lines of one turn are listed once.

| | Port's game | Original's game |
|---|---|---|
| Class for Grendarl | 6: 0.5 a pod | 7: 0.35 a pod |
| Colony ships | one, then a SystemColony ship finished on turn 29 | three at Rosa on turn 27 |
| People put down | 0.5 on turn 28, 0.5 on turn 30 | 1.05 on turn 29 |

* **The port from the original's turn 27 save**, Rosa III listed: with 20 dice, all 20 land three ships on turn 29 and found
  the colony that turn with 1.06 units. QA saw turn 29 in the original.
* **The port from QA's turn 26 save**, Eta Serpentis I listed: with 40 dice, all 40 land one ship on turn 28 (0.52 units, no
  owner). The second lands and founds the colony on turn 30 in 28 of them and on turn 31 in 12. QA saw turn 30.
* Eta Serpentis IV, earlier in that game, is class 5: 0.65 a pod, and the second landing line four turns after the first
  is again a second ship. That one is read from the class and QA's lines; no save of those turns is at hand.
* **The original's saves** (the long game's 72 and the backups, computer empires for the most part): 64 times people
  arrived on an empty planet and it was still nobody's in the next save, all with under a unit: 21 on class 4, 13 on class 5,
  8 on class 6 (from about 0.5) and 20 on class 7 (about 0.35), two on better ones. In every fifth save of the long game, 185
  planets nobody owns hold an empire's people; not one of them holds a unit or more.
* **Computer empires** land by the same code in both games. **Outposts** put down 0.05 whatever the class and go through
  the same ownership check, so their planet stays nobody's. No outpost landed in the saves at hand, so for them this rests on
  the code (`0x462bc0`) alone.

Climate, which explained the first colony's turn in [first-turns.md](first-turns.md), is half of this; how many ships
land together is the other half. Test: `a_poor_planet_takes_two_colony_ships`.
