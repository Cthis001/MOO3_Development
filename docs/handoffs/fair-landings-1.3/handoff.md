# Handoff: landings follow fair rules in 1.3 (row 10.29), 2027-01-02

[Plan](../../plans/fair-landings-1.3.md), with the choices made where the original gives no answer (A to F there). Games of 1.3 only; the
original's play as before.

## What this thread did

Part 1, the client only, without a protocol number:

* **GROUND FORCES** counts only units of the force's own type for the minimum at its core (bug 69; `ground::formation_rules` takes `own_type`).
* **CEDE ALL** in the bombardment phase leaves committed planets alone (bug 106; `Orbital::cede_all`).

Part 2, the turn, network protocol 179, all asked by `GameState::landings_are_fair`:

* **Troops die with their ships** as the battle ends (bug 186; `battle::fight_scheduled_battles`).
* **The landing buttons land one's own** troops (bug 107; `bombardment::Place::lands`).
* **Militia bear the planet's owner's equipment** (bug 198), in the battle and on its DETAILS tab.
* **Broken-up troops wait five turns** (bug 146). The count goes down once, before the turn's orders (`GameState::regroup_pools`).
* **Unarmed ships defend no planet** (bug 179; `battle::can_defend`). They get away whole (`battle::get_away`).

1.3 games begun on protocol 145 to 178 load by `PastRules::landings_unfair`.

## Checked

Tests with made-up rules, in both versions and by the rule before. Not seen on a screen with the original's files.
- Not run yet: the long checks with the original's files and the trial games on
  the Windows PC. The pull request stays a draft until they are in.

## QA, in a 1.3 game and the same in an Original game

1. **GROUND FORCES** at a planet, with infantry and armor in the reserves: TYPE Infantry, AUTO-BUILD. Take infantry out until fewer are
   left than the first line asks for, and put armor in so that the total is enough. 1.3: the first line is red and ACCEPT grey.
   Original: black, and ACCEPT works. Put the infantry back: both accept.
2. **CEDE ALL.** Win the assaults of two planets in one turn. In the BOMBARDMENT PHASE commit the first on AI Control and note its
   buildings and people, then press CEDE CONTROL AND COMMIT ALL. 1.3: on the next turn the first planet is as noted. Original: it
   was attacked once more. The same with the first on Control Combat, one BOMBARD PLANET and DONE.
3. **Lost transports.** Assault a planet with warships and two transport task forces, and lose one of the transports in the battle. 1.3:
   the BOMBARDMENT PHASE's troops are those of the transports left. Original: those of both. Lose all: 1.3 shows 0 troops, and AI
   Control lands nobody. Original: AI Control lands them, and there is a ground battle.
4. **An ally's troops.** With an ally's troop transports in your battle: LAND ALL TROOPS. 1.3: only your units are in the GROUND COMBAT
   PHASE, and the ally's are aboard still. Original: both land.
5. **Militia.** Land on a planet with people, by an empire with better ground weapons than its owner. In the battle's window, DETAILS of a militia
   unit: 1.3 names the owner's weapon, armor and shield, Original the attacker's.
6. **Regrouping.** Disband a transport task force with troops aboard, END TURN. The SitRep says 5 turns. GROUND FORCES, Delay Box: 1.3 shows
   (5), then (4), (3), (2), (1) on the next turns, then the units are free. Original: (3), (1), free.
7. **A colony ship at a planet.** Leave a task force of one unarmed colony ship at a colony of yours with no missile, beam or fighter base, and let
   an enemy assault it. 1.3: the SitRep says that the planet had nothing to defend it, and the colony ship is turned back unhurt.
   Original: "a terrible defeat", 0 percent. With an armed ship there both have the battle.
8. **Two players** over a network in 1.3, a few turns with an assault and a landing: no desync.

## Not bugs

* In a 1.3 game begun before this, units already waiting go on from the number they have.
* A task force that loses its last transport and keeps its escorts loses the troops in 1.3. In the original they go back to the pool.
* System ships at a planet that falls without a fight stay there.
* Battles among computers are always fought, in both versions, so unarmed ships can be shot there.
