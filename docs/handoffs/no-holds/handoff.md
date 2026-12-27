# Handoff: no holds on sections 1 to 9, and what is left outside space battles, 2026-12-26

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](../../project-plan.md). The handoffs before
([parts that turn](../../handoffs/parts-that-turn/handoff.md),
[double clicks on a slow computer](../../handoffs/slow-double-clicks/handoff.md),
[a saved SitRep's wording](../../handoffs/saved-sitrep-wording/handoff.md),
[clicks on planets](../../handoffs/planet-list-clicks/handoff.md),
[the bombardment screen](../../handoffs/bombardment-screen/handoff.md),
[a spy's link](../../handoffs/spy-link-picks-a-line/handoff.md),
[the ground battle's screen](../../handoffs/ground-battle-screen/handoff.md),
[which list ESPIONAGE opens on](../../handoffs/espionage-opens-on-agents/handoff.md),
[the star under the pointer](../../handoffs/star-under-the-pointer/handoff.md),
[where texts break](../../handoffs/text-breaks/handoff.md),
[the landing at Pinell](../../handoffs/landing-at-pinell/handoff.md),
[when CONFIRM DESIGN is grey](../../handoffs/confirm-design-grey/handoff.md),
[Stealth designs](../../handoffs/stealth-auto-build/handoff.md),
[what the item panels open on](../../handoffs/engines-panel-opening/handoff.md),
[landing with no troops left](../../handoffs/landing-without-troops/handoff.md),
[the Senate's percent signs](../../handoffs/senate-percent-signs/handoff.md),
[the long game's money](../../handoffs/long-game-money/handoff.md),
[FOREIGN MATRIX](../../handoffs/matrix-declared-wars/handoff.md),
[an empire fallen to revolt](../../handoffs/empire-fallen-to-revolt/handoff.md),
[AUTO-BUILD](../../handoffs/auto-build-capacity/handoff.md),
[the Finance figures](../../handoffs/finance-figures/handoff.md),
[the computers' wars and spies](../../handoffs/computer-wars-and-spies/handoff.md),
[CREATE GAME after a cancelled resume](../../handoffs/cancelled-resume/handoff.md),
[the turning cruiser](../../handoffs/turning-cruiser/handoff.md),
[rebel planets](../../handoffs/rebel-planets/handoff.md),
[sliding panels](../../handoffs/sliding-panels/handoff.md),
[the menu screens](../../handoffs/menu-small-differences/handoff.md),
[parity floors](../../handoffs/parity-floors/handoff.md),
[the weight of the text](../../handoffs/text-weight/handoff.md),
[the encyclopedia's lists](../../handoffs/encyclopedia-lists/handoff.md),
[late saves](../../handoffs/late-saves/handoff.md),
[the opening movies](../../handoffs/startup-movies/handoff.md),
[resizing the window](../../handoffs/window-resize/handoff.md),
[the turning ship](../../handoffs/ship-design-preview/handoff.md),
[a planet taken by invasion](../../handoffs/conquered-planet/handoff.md),
[os error 997](../../handoffs/net-os-error-997/handoff.md),
[computer players' races](../../handoffs/computer-players-races/handoff.md),
[attacks and relations](../../handoffs/attacks-and-relations/handoff.md),
[scrolling panes](../../handoffs/scroll-pane-heights/handoff.md),
[building names](../../handoffs/building-tag-names/handoff.md),
[the Senate's start](../../handoffs/senate-start/handoff.md),
[orbital stations](../../handoffs/orbital-details/handoff.md),
[a lost defence](../../handoffs/lost-defence-sitrep/handoff.md),
[star names](../../handoffs/star-names-lost-contact/handoff.md),
[stray marks](../../handoffs/diplomacy-stray-marks/handoff.md),
[the gift's message](../../handoffs/gift-message/handoff.md),
[battles called off](../../handoffs/called-off-battles-network/handoff.md),
[the wheel](../../handoffs/wheel-distance/handoff.md),
[first contact](../../handoffs/first-contact/handoff.md),
[DEA figures](../../handoffs/dea-output-figures/handoff.md)) still stand for
what they list under "Left", as do the older ones they name.

## What this thread did

cthis, 2026-12-26: "any delay of the plan on 9 and below remove and proceed", read as sections
1 to 9. Only 9.67 (Discord invites) stays on hold.

* PR 667: the holds are off in the plan.
* PR 668: QA's items 316 to 320 ([plan](../../plans/qa-copy-b-316-to-320.md)).
* PR 670: letters in text boxes are marked with the mouse
  ([plan](../../plans/mark-text-in-boxes.md)), and a ship picture dragged onto a star sends its
  task forces there.
* The PR this file came with: a task force with an order that loses its last colony or
  outpost ship, or its last transport, ends; its other ships go to the reserve and its troops
  to the pool ([plan](../../plans/forces-without-colony-ships.md)). Protocol 56. The threads on
  space battles change turn rules too: whoever merges later takes the next number.

## Left outside space battles, in this order

One PR for each subject. Each was found by comparing the two games or the code, and none
stops a game.

1. Escape on a planet's screen opened from the Planets list goes back to the list in the
   original (QA saw it, turn 200 of the Klackon game), to the galaxy map in the port.
   ENVIRONMENT's "View Specific to" lists 20 species in the original, 8 in the port. On
   Personnel the emblems are half the size, the counts 23 pixels too far left, and a sixth row
   shows cut off in the original. Exchange Items: ADD SELECTED greys by the other side's list.
   QA's 321: just after loading the turn 200 Klackon save, SURVEY of another empire's planet,
   Alahain-B I (Muror), shows 18759 / 66020 in the original and 18759 / 52488 in the port;
   a turn later both show 52488. QA's guess, not proven: the original shows a figure from the
   save where the port works it out anew ([background](../../plans/survey-most-people.md)).
2. Up, Down, Page Up and Page Down in lists (`0x7075a0`).
3. Ship Design, CURRENT DESIGNS: +, -, REMOVE and the item panels work there and light CONFIRM
   (`0x90b080`); the mark after an obsolete design's name with Hide Obsolete off.
4. Small faults of drawing: the header line and the black tick of LOAD GAME and LOAD DEV PLAN
   (at y 389, x 107 to 116); the edges of the tabs UNREST and POPULATION CHANGES on the planet
   screen; Victory's grey headings for a victory that is off, its HISTORY drop-down and forced
   labour; a click on the PLANETARY heading lets the pick go; FIND IT lights its row; a filter
   that hides the picked planet drops the pick (`0x4c881b`); drop-downs scroll near their edges;
   "ETA: 0 turn(s)"; the bar of a star panel's list; a department's open panel slides shut as
   the department is left.
5. RESUME GAME's LOAD GAME panel in MULTI-PLAYER SETUP. The computer's own orders on turn 1 and
   as an auto-run starts: another thread has QA's 314 and 315 (turn 1's figures), so read what
   it did first.
6. The plan's rows 8.3, 8.5, 8.6 and 8.8 call some functions "not checked yet". Most have a
   verdict in `docs/parity/function-verdicts.tsv`; the notes can be cleared.

4.12 (two real PCs) waits only for the Linux PC to be on.

## Good to know

* Not watched in a running copy of the original, only read in its code: the green ground of
  marked letters, the fleet drag, and the rule for spent task forces.
* The original marks nothing on a double click right at a blank; the port does the same.
* `MOO3_RE/ency_order/live.py SCRIPT.py` runs a client window of its own on the turn 200 save
  and posts clicks, drags and keys to it alone; `shot.sh` and `race.sh` take pictures without a
  window.
