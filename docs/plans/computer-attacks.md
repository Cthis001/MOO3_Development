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

**Two faults, both fixed (protocol 115): computers attack, and planets change owner, as often as in the original now.**

**Why some never attacked.** A computer attacks only stars in the *target's* own set of threatened stars, and no way it plans passes a star of an empire it has no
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
| | the port now | 24 | 5.5 ± 0.5 | 3.4 ± 0.3 | 3.0 ± 0.1 | 1.3 ± 0.1 | 0 | 0.4 ± 0.1 |
| | the port before | 24 | 4.3 ± 0.5 | 2.8 ± 0.3 | 3.3 ± 0.1 | 1.4 ± 0.1 | 0 | 0.8 ± 0.4 |
| 80 | the original | 13 | 20.9 ± 1.1 | 5.9 ± 0.3 | 5.5 ± 0.2 | 4.9 ± 0.3 | 0.3 ± 0.2 | 3.1 ± 0.7 |
| | the port now | 24 | 20.8 ± 1.4 | 5.6 ± 0.3 | 5.5 ± 0.2 | 3.9 ± 0.2 | 0.04 ± 0.04 | 3.3 ± 0.4 |
| | the port before | 24 | 16.3 ± 1.8 | 4.8 ± 0.4 | 6.6 ± 0.2 | 4.6 ± 0.2 | 0.08 ± 0.06 | 3.4 ± 0.6 |
| 122 | the original | 9 | 55.7 ± 4.7 | 7.7 ± 0.4 | 11.3 ± 0.7 | 11.4 ± 0.9 | 0.9 ± 0.4 | 15.4 ± 2.3 |
| | the port now | 24 | 54.2 ± 3.3 | 7.0 ± 0.3 | 10.7 ± 0.4 | 9.4 ± 0.4 | 0.8 ± 0.3 | 18.6 ± 1.6 |
| | the port before | 24 | 41.7 ± 3.8 | 5.8 ± 0.3 | 14.0 ± 0.6 | 10.6 ± 0.4 | 0.7 ± 0.3 | 18.5 ± 1.7 |

(± is the standard error of the mean.) "Lost to nobody" is bombed empty or in revolt. In both, all 9 empires but a rare one are alive at turn 122.

**What a second player changes.** Nothing in the rules, and a network game plays the same turns. But a person who gives no orders keeps a home that
nobody could attack, so two of them shut in more computers. Eight games each to turn 141, nobody giving orders:

| People | Rules | Attacks set out | Empires that ever attack, of those in the game | Planets captured |
|---|---|---|---|---|
| 1 | before | 43.9 | 5.5 | 1.25 |
| 1 | now | 60.0 | 6.6 | 0.88 |
| 2 | before | 30.4 | 3.0 | 0.88 |
| 2 | now | 49.0 | 6.1 | 1.50 |

(The eight-game table was measured with the homes alone put right, before the trades below.)

**Planets that change hands.** Six such planets of the original's games were looked at one by one. Two were conquered, and the port conquers them too from
the same save (51 and 59 of 60 dice). The other four were *traded*: the turn after a computer's exchange was accepted, between allies. The port's
computers traded technologies only. In the original they draw from all goods, planets and promises too (`0x6210b0`, `0x5bcd40`), and ask for planets only in
systems where they have settled themselves (`presence.rs`). The port also weighed each technology by all its giver knows, not by those the taker lacks, which left a
planet no chance. Both are put right (`PastRules::technologies_only_traded` before it). Over the 503 exchanges in the saves of 13 original
games, 987 of 990 stored technology weights and all 14 of planets are now the port's. From the same saves the port expects 13.4 exchanges with a planet; the
original made 13. In [diplomacy.md](../reverse-engineering/diplomacy.md), "An exchange a computer empire proposes".

By turn 122 planets went to an empire at war with the owner 2 times in 9 games of the original and 9 times in 24 of the port, and to one at peace 6 and 9
times. The counts are small: planets change owner seldom in both, and in 4 of the 9 original games none did, so a game without a capture,
as QA's was, can happen there too.

**Left.** Computers have about a fifth fewer warships in task forces than the original's (turns 80 and 122), before the change too. Done 2026-12-30: [warships in task forces](warships-in-task-forces.md).
A game begun by an older build keeps its homes as they were made, so QA needs a new game to see the difference.
