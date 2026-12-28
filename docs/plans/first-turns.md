# A new game's first turns, as QA played them (2026-12-28)

QA played one new game (Human, Easy, 2 Arm Large, 8 computer empires) for 29 turns in the original and one in the
port, and saw four differences. One game of each cannot tell a fault from chance.

## Steps

1. Read the first saves of eight fresh games of the original (`MOO3_RE/young_money/g1` to `g8`, 72 empires) for
   treasuries, technologies shown and home systems, and make new games of the port with the same settings to set
   beside them.
2. Treasury: look for an abandoned colony in the home system, in both games, and play such an original save on.
3. Research tab: list what each empire is shown at turn 1 by the original's rule (`0x457a00`, `0x55be80`).
4. Destination: read what the original writes there (`0x589460`) and when.
5. Colony: send the first colony ship to every free planet of eight original home systems and count the turns.
6. Correct what is a fault, with a test; write down the numbers of what is not.

## Found

| What QA saw | Verdict |
|---|---|
| Turn 1's treasury 2.8k (-492) in the port, 171 (+46) in the original | Chance. The original does it too |
| UPCOMING POSSIBILITIES empty on turn 1 for Economics | Chance. The original's is empty as often |
| "Destination: None" after CREATE COLONY | **A fault, corrected** |
| The colony stood on turn 2, on turn 8 in the original | The planet, not the way there. The same rule in both |

**Treasury.** An abandoned colony on another planet of the home system pays its finder as the game is made
([planet-specials.md](../reverse-engineering/planet-specials.md), "At home"). Game 5 of the original has one: empire
3 opens with 3,588 AU, 3,366 of it from the colony on its first planet. It spends the
money: it had 3588, 2887, 2505, 2051 and 2003 AU on turns 1 to 5. The port, from the same first
save with 60 dice, has 2885 to 2918, 2464 to 2572, 1982 to 2126 and 1722 to 2033 on turns 2 to 5. QA's port
game had such a colony on Nilus VII, worth 2,478 AU. The planet's bank is the planet's own money, so it never
agrees with the top bar, in either game.

**Research tab.** At turn 1 an empire is shown technologies whose first field is at most five levels short, and
those levels are rolled for each empire. In Economics that is none, one or both of Advanced Policy Theory and
Interchangeable Policy Structures. None: 6 of 72 empires in the original (2 of the 8 players), 5 of 108 in the port.

**Destination.** The original writes the planet a force is sent to settle by name, as soon as the button is
pressed; else the end of its route, unless that is the star on show; else "None". The port wrote the route's end
only and did not count this turn's orders. A star not explored yet reads "Unexplored" there, and a system ship sent
to settle names its planet too.

**Colony.** The ship is at the star already, so it lands as the turn ends in both games. The planet becomes a colony
once a whole unit of people lives there. A pod puts down 1.1 on the four best climate classes (0 to 3), 0.8 on class
4, 0.65, 0.5 and 0.35 on the rest. Sent to every free planet of the eight home systems, the port's colony ships had
their colony on turn 2 on every planet of classes 1 to 3 and on turns 6 to 9 on class 4; on classes 5 to 7
on turn 11 or later, if at all in the 16 turns played. QA's Sirius III is class 4 for Humans: turn 8 fits, and
so do its 1.095 people at turn 10 (the port has 1.029 at turn 8 on such a planet and adds 0.033 a turn). QA's Nilus III is class 3, so turn 2 is right.
