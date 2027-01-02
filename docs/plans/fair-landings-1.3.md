# Plan: landings follow fair rules in 1.3 (row 10.29)

Bugs 69, 106, 107, 146, 179, 186 and 198 of [`original-bugs.md`](../original-bugs.md), chosen for 1.3 by cthis (2026-12-31). Games of
1.3 only: the original's games and every older save play as before. It comes in two parts, because two of the seven are only about
what a screen offers.

## Part 1: the screens (the client only, no protocol number)

* **69.** GROUND FORCES asks for a minimum of units *of the force's type* at its quality. In 1.3 only those count, so ACCEPT stays grey and the
  first rule red until they are in. AUTO-BUILD, and so every computer empire, always takes that many of the type: no turn changes. The
  order itself is not checked against the rules, in either version.
* **106.** CEDE ALL in the bombardment phase orders nothing for a planet already committed. The others were attacked by the computer as
  the turn was played, as before.

## Part 2: the turn (protocol 179)

| Bug | The original | 1.3 |
|---|---|---|
| 186 | Troops aboard ships lost in the battle are weighed and landed until the turn ends | They are lost with their ships, as the battle ends |
| 107 | LAND TROOPS and LAND ALL TROOPS land the allies' troops too | They take one's own task forces alone. The quarter a press lands is a quarter of those, and the buttons are lit for those |
| 198 | Militia fight with the attacker's equipment | With that of the planet's owner |
| 146 | Broken-up troops lose two of their five turns each turn | One each turn |
| 179 | Any ship of its side, a colony ship too, makes a battle of a planet without bases | Only a ship that can fight does, or an orbital ship |

One field of `PastRules` for all five (`landings_unfair`), for they come in one build; `GameState::landings_are_fair` asks it and the edition.

## Choices where the original gives no answer

* **A. Which troops are lost (186).** What the ships left have no room for, the last force's last units first, as the original does at the end of
  the turn. A force with nobody left is no force. So when a task force loses its last transport and keeps its escorts, the troops die;
  in the original they go back to the pool.
* **B. An ally's troops stay aboard (107).** One person leads the side, so an ally's troops do not land at that planet that turn.
  The computer's step never landed them either. Ships of the whole side still bombard.
* **C. When the five turns begin (146).** The report and the delay box say 5 on the turn the player reads of it, whatever broke the force up, and
  the units are free five END TURNs later. So the count goes down before the orders of a turn, and only units that waited already.
  Units that wait in a 1.3 game begun before this go on from where they are.
* **D. What becomes of the unarmed ships (179).** They get away, as from a battle: their task forces turn back to where they came from
  (`battle::turn_back`), and a colony ship's owner is told. None is lost. System ships have nowhere to go and stay.
* **E. What can fight (179).** A design with a gun, a missile rack or a fighter bay. An orbital ship always counts: it is part of the
  planet's defence, and the computer does not land while one is there.
* **F. Battles among computers (179)** are not paired in either version: they are always fought, and unarmed ships may be lost in them.

## Steps

1. Part 1, with tests in both versions; its own pull request.
2. Part 2: tests first (`crates/moo3-sim/tests/fair_landings.rs`), one start played by both versions for each bug, and a 1.3 game by the
   rule before, which must be the original's.
3. The screens that repeat a rule: GROUND FORCES' militia (`ground_window::arms_of`), ORBITAL ATTACK's buttons (from `Figures`).
4. Protocol 179, its two kept saves and the lines in `past-battles.txt` and `past-ruins.txt`, written anew once 175 to 178 are on main.
5. On the Windows PC, when the coordinator says so: the 77 older saves of 1.3, the 247, parity, the client's planet screen tests, and trial
   games with the original's files, with and without the rule: landings won and lost, planets changing hands.
6. Bug rows, plan row, the reverse-engineering notes, `save-format.md`, handoff.
