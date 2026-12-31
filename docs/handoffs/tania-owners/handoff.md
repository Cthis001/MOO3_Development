# Handoff: why the port kept the Tania planets (row 7.4), 2026-12-31

## What this thread did

[Plan and figures](../../plans/tania-owners.md). No rule and no code changed; network protocol 144 is free.

* **Chance.** From QA's turn-200 KLACKON save the original loses Tania II, III, I and IV on turns 203 to 206, the port none. One draw decides it: where the
  Trghugu's 14 armadas at Pinell go on turn 200. The original picks Tania with 6 of 18 dice, the port with 46 of 200, from the same five stars.
* QA's three runs of the original loaded the same save, so they rolled the same dice.
* Played to turn 206 with dice that pick Juza the original keeps all four planets too.
* With dice that pick Tania the port loses the four planets on the original's turns, 7 of 7.

## Left, as leads

* **A troop transport after a load.** Load the original's save of turn 201 instead: the port's Trghugu land on Tania II on turn 203 and hold it with 12 million people;
  the original's do not (3 dice of the port, one run of the original). After the load the original breaks up the transport already on
  its way and forms two new ones, the port lets it fly on. Start at `0x630560` and `0x6319c0`; the save's own list holds that transport already, so it is listed twice.
* **The way round.** The Trghugu's small forces at Firma and Ket go to Pinell by Juza, Wazn and Hapi in the original (61 of 61), by Psi Caneri, Jotunhe
  and Alahain-B in the port (151 of 151).
* Tania IV keeps 18.15 million on turn 204 in the port with every die, 18.79 in the original with two different dice. Not looked at.
* What [the thread on the fastest ships](../fastest-ships-first/handoff.md), the threads before it and those they name list under "Left" stands.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* Several runs of the original from one unchanged save are one run. Change its dice first (`play.py`).
* A save loaded in the middle of a game is not that game played on: the computers look at all their fleets again (bug 104).
* `MOO3_RE/tania-owners`: `play.py DIR SAVE FIRST TURNS SEEDS` plays a save on in a copy of the original with other dice and cedes its battles, one copy at a
  time; `zz_tania.rs` with `run.sh` lists an empire's task forces and the owners at Tania in the port.
