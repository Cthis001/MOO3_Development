# Handoff: the SHIP DESIGN screen in 1.3 (row 10.42), 2027-01-02

## What this thread did

[Plan](../../plans/ship-design-1.3.md), with a table of what each bug does now. The client only: no protocol number, no `PastRules` entry, no new
kept save. A game of the original's keeps all twenty bugs (91, 137 to 141, 169 to 174, 182, 187 to 189, 208, 210 to 212).

* **A changed design is never dropped unasked**: every way out asks the game's own DISCARD CHANGES? first, and YES goes on with what was
  pressed (`Hud::leave_asked`, `DesignLeave`).
* **The details, figures and lit buttons follow the design at once**, and the item panels open on what the design has (`Panel::open`).
* **Armor not researched cannot be had**: it gives way to the best before it that the empire has (`designer::Draft::of_known`).
  The screen can no longer make such a design, so the turn has no new rule. CURRENT DESIGNS still shows a premade one as it is built.
* No text of our own.

## Choices made

* Only parts put in, taken out or counted are a change, as in the original. A size, class, mission or name alone does not ask, nor does a
  design fresh from AUTO-BUILD.
* The turn timer and auto-run do not ask, or one player could hold up a network game.

## Checked

Unit tests in both versions with made-up ship parts (`made_up_yard.rs`, `design_panels/tests_v13.rs`), which run without the original's files.
**Not seen on a screen**: the cloud has no original files, so clicks and pictures on the real layouts are for QA, above all steps 5, 8 and 9.

## QA, in a new 1.3 game and the same in an Original game

Open SHIPYARDS, SHIP DESIGN. "Original" says what an Original game must still do.

1. The figures under the bar: 1.3 ends in the hull's whole space (198 / 200), Original in one less (198 / 199). (91)
2. NEW DESIGN with an empire without Very Light Armor: 1.3 opens on No Armor with no armor points, and CONFIRM DESIGN makes it so. Original
   opens on "Titanium" with 100 points. On CURRENT DESIGNS a premade design shows alike in both until a part is changed. (208)
3. DEFENSE on a design with shields: 1.3 has ADD SHIELDS ticked on that shield. Untick it, CONFIRM: the shields are gone. Original: unticked,
   and they stay. (137)
4. WEAPONS, direct fire, HOW MANY? 5, then another technology: 1.3 keeps 5 and CONFIRM adds 5; Original adds 1. MISSILES: tick a chassis
   option, go to another tab and back: 1.3 shows it ticked. The recharge of a missile or fighter reads as a time, alike in the panel
   and in SELECTED ITEM INFORMATION. (138, 139, 140)
5. ENGINES on a fresh design: 1.3 has figures at once, and they follow each engine picked. Then WEAPONS, press ENGINES, CANCEL: CONFIRM DESIGN
   is lit in 1.3, grey in Original. (187, 188, 189)
6. Pick another size, class and mission: details, picked part and Stealth box are drawn again at once in 1.3. With the Stealth box ticked,
   CONFIRM DESIGN unticks it. AUTO-BUILD right after that shows the design it makes. (141, 172, 169)
7. Press + on a part, then each of: FLEETS, a bottom tab and its key, SITREP, the encyclopedia, Escape, `g`, TURN and its key, the tab that is
   open, and on CURRENT DESIGNS another design, each filter, Hide Obsolete, MARK OBSOLETE, also with Shift. 1.3 asks DISCARD CHANGES?
   each time: NO leaves all as it was, YES goes where you pressed. Right after, CONFIRM DESIGN is grey on CURRENT DESIGNS. Original asks only for the
   tabs, AUTO-BUILD and CLOSE. With nothing changed neither asks. (170, 171, 210)
8. With an item panel open, turn the wheel over it where a list lies behind: 1.3 scrolls only the panel. Beside it the lists scroll. (173)
9. CURRENT DESIGNS with an item panel open: the three filters are grey and do nothing in 1.3. (212)
10. CURRENT DESIGNS with filters that leave NONE: 1.3 shows no design, CONFIRM DESIGN and the four item buttons are grey, CLEAR QUEUED is away.
    Back to ALL: the first design shows. (174, 211)
11. Pick the last part of a long design, then a design with few parts: 1.3 picks its armor line. (182)
12. A design confirmed in 1.3 can be built the same turn and is there after END TURN, in a network game of two as well.

## Left, as leads

* In an Original game the port's grey - at 1 and + at 999 still mark the design changed. The original's grey buttons take no click.
* Both versions: STATISTICS gives an engine's share of the hull as its space and does not follow the speed box; AUTO-BUILD's name does not
  follow a size picked later; after CONFIRM DESIGN on CURRENT DESIGNS the first design is picked, not the new one; used space is cut, not
  rounded, so a tiny overfill reads "200 / 200" in red.
* What the threads before this one list under "Left" stands.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).
