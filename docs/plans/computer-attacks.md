# Plan: do computer empires attack as often as in the original? (rows 7.4 and 7.8)

QA's two-player game with 8 computer empires ran to turn 141 with nobody giving orders. No planet was captured, all 8
lived, and Til-Maul, at war with player 2 from turn 5 with 104 warships and a lane to player 2's home, never left its star.

## Steps

1. A measuring test (`crates/moo3-sim/tests/attack_compare.rs`) that counts, by turn, each empire's warships in
   reserve and in task forces, task forces away from its systems, attack duties, battles, planets captured and empires
   lost, in the port's games and in the original's saves.
2. One turn from each of the original's saves over many dice, and the long games played on, against the original's own saves.
3. QA's game: replay it, print why Til-Maul attacks nobody each turn, and look for such an empire in the original's saves.
   Play the same game with one person, and with a computer in player 2's place, for what a second person changes.
4. If the port differs beyond chance: trace what decides it in the original's program, port it behind protocol 115 with
   `rules-N.moo3save` and its line in `past-battles.txt`, and run `driver.sh parity` before and after.
   If it is chance: the figures here, and no rule changed.
5. Plan rows, handoff, one pull request.

## Outcome (2026-12-30)

**A fault, and fixed (protocol 115): computers attack as often as in the original now. They still conquer fewer planets, see "Left".**

**The cause.** A computer attacks only stars in the *target's* own set of threatened stars, and no way it plans passes a star of an empire it has no
treaty with. The function that makes a new game's homes (`0x4062d0`) ends by calling star slot 38 (`0x6d5860`) for each, which
puts the home in both of its owner's sets, border and threatened. The port had only the exception for an empire that breaks away
later (`0x675c00`), so in a game begun in the port no home was ever a target, and an empire with occupied homes on every side had none at all.
That was Til-Maul: its neighbours were player 2's home and Deli's. In QA's game two more wars, Deli with Radrirur and Nomanngh with
Xtaparak, had no target within reach either. Games loaded from the original's saves bring the sets with them, so no comparison with
those saves could show it. Now `frontier::new_homes` marks the homes as a game is made (`PastRules::homes_unmarked` before it).

**The turn rules themselves match.** The original's long game played on from turn 30 for 35 turns with 8 dice: 5 to 13 attacks set out, 9 in
the original; from turn 65: 12 to 26 against 18. Planets captured from turn 65: none to 2, 2 in the original.

**New games with 8 computers** (Cluster Small, Easy, few short lanes, Human, auto-run), a game's mean:

| To turn | Games of | Number | Attacks set out | Empires that attack | Warships at home, an empire | In task forces | Planets that change owner | Lost to nobody |
|---|---|---|---|---|---|---|---|---|
| 50 | the original | 13 | 5.5 ± 0.7 | 3.3 ± 0.3 | 3.1 ± 0.1 | 1.7 ± 0.1 | 0 | 0.7 ± 0.4 |
| | the port now | 24 | 5.8 ± 0.5 | 3.6 ± 0.3 | 3.0 ± 0.1 | 1.4 ± 0.1 | 0 | 0.8 ± 0.4 |
| | the port before | 24 | 4.1 ± 0.4 | 2.9 ± 0.3 | 3.4 ± 0.1 | 1.4 ± 0.1 | 0 | 0.5 ± 0.2 |
| 80 | the original | 13 | 20.9 ± 1.1 | 5.9 ± 0.3 | 5.5 ± 0.2 | 4.9 ± 0.3 | 0.3 ± 0.2 | 3.1 ± 0.7 |
| | the port now | 24 | 20.0 ± 1.5 | 5.8 ± 0.3 | 5.7 ± 0.2 | 4.0 ± 0.2 | 0 | 3.3 ± 0.6 |
| | the port before | 24 | 16.5 ± 1.5 | 4.6 ± 0.4 | 6.8 ± 0.2 | 4.5 ± 0.2 | 0 | 2.8 ± 0.5 |
| 122 | the original | 9 | 55.7 ± 4.7 | 7.7 ± 0.4 | 11.3 ± 0.7 | 11.4 ± 0.9 | 0.9 ± 0.4 | 15.4 ± 2.3 |
| | the port now | 24 | 49.5 ± 3.4 | 7.1 ± 0.3 | 11.2 ± 0.4 | 9.3 ± 0.5 | 0.3 ± 0.1 | 18.1 ± 1.7 |
| | the port before | 24 | 44.3 ± 3.1 | 5.8 ± 0.4 | 14.8 ± 0.7 | 10.5 ± 0.5 | 0.5 ± 0.2 | 16.8 ± 1.6 |

(± is the standard error of the mean.) "Lost to nobody" is bombed empty or in revolt. In both, all 9 empires but a rare one are alive at turn 122.

**What a second player changes.** Nothing in the rules, and a network game plays the same turns. But a person who gives no orders keeps a home that
nobody could attack, so two of them shut in more computers. Eight games each to turn 141, nobody giving orders:

| People | Rules | Attacks set out | Empires that ever attack, of those in the game | Planets captured |
|---|---|---|---|---|
| 1 | before | 43.9 | 5.5 | 1.25 |
| 1 | now | 60.0 | 6.6 | 0.88 |
| 2 | before | 30.4 | 3.0 | 0.88 |
| 2 | now | 49.0 | 6.1 | 1.50 |

**Left.** *Conquests are rarer in the port.* Of the planets that changed owner, those whose new owner had an attack under way were 6 in the
original (4 by turn 80 in 13 games, 2 more by turn 122 in 9) and 2 in the port's 24 games. The rest went to empires at peace, by revolt. The counts are small.
In 4 of the 9 original games no planet changed owner by turn 122, so QA's game without one can happen there too. Computers also have about a fifth fewer
transports on their way.

Computers have about a fifth fewer warships in task forces than the original's (turns 80 and 122), before the change too. Not looked into.
A game begun by an older build keeps its homes as they were made, so QA needs a new game to see the difference.
