# Handoff: the technologies a new game starts with (row 8.12), 2026-12-29

## What this thread did

No fault, and no code changed. [Figures](../../plans/starting-technologies.md).

* **The armor a new game starts with is chance in both games.** Very Light Armor, Light Armor, ECM I, ECCM I, Spinal Mount
  and Fighter Mass Driver are rolled for each empire by its race's chance: 89% for a Nommo, 73% for a Human.
* **The odds are the same**: 145 new games of the original against 1,600 of the port agree for each of the six, for Very
  Light and Light Armor together, and for each race. Players get the same odds as computers.
* **What QA saw is one roll.** A player without Very Light Armor gets Titanium "No Armor", 10 AU and 100 points (bug 208, kept).
  That is about 1 Nommo game in 9, in the port too.

## For QA

* Compare starting technologies only over many games, or load one game's save in both. Four more Nommo starts will most
  often all have Very Light Armor; any mix of the six is right.
* Improved Thrusters needs Energy level 5, so nobody has it at the start but by an early find. That is rare in both
  games (2 of 530 empires, 14 of 6,400).

## Left

* Nothing of this goal. The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* Set races side by side: a Human's chance is 73% and a Psilon's 89%, so a mix of races shows differences that are none.
* The probe and its counting scripts are in `MOO3_RE/starttech` (`zz_techs.rs`, `count3.py`). It reads the original's first
  saves in `MOO3_RE/turn1news`; a later save has the same tree.
