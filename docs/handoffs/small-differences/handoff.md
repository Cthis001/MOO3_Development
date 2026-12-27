# Handoff: small differences outside space battles, 2026-12-27

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](../../project-plan.md). The handoffs before
([**computer-led fleets**](../../handoffs/computer-led-fleets/handoff.md),
[the space battle's controls and looks](../../handoffs/space-battle-controls/handoff.md),
[what was left outside space battles](../../handoffs/outside-space-battles/handoff.md),
[parts that turn](../../handoffs/parts-that-turn/handoff.md),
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

* PR 676 ([plan](../../plans/small-differences-1.md)): Escape goes back to the Planets list, the
  spies' lists show whole emblems, ADD SELECTED greys as the original's, and SURVEY shows QA's
  66020 on a save just loaded (QA 321).
* The PR this file came with ([plan](../../plans/list-keys.md)): Up, Down, Page Up and Page Down
  go to the list under the pointer.
* QA's fleet drag that did nothing on a black map: the drag works in a window with QA's own build.
  The map had been scrolled to an empty corner of the galaxy, which the original's limit
  allows too ([original bug 199](../../original-bugs.md)); the `h` key brings it back. In the original the map
  also went black as the fleet was let go, from a normal view. Its code sends the order and does
  not explain that.

Space battles have their own list, in the handoff above.

## Left outside space battles, in this order

One PR for each subject. None stops a game.

1. **CURRENT DESIGNS can be edited in the original.** Read in the code, not built yet:
   * Picking a design copies it into the work design (`0x517c10`, `0x5099a0`), so +, -, REMOVE
     ITEM and the four item panels work on it as on NEW DESIGN. They set `0x90b080`, and
     `0x516b40` lights CONFIRM DESIGN there only while that is set. Picking another design does
     not clear it, so CONFIRM stays lit.
   * CONFIRM (`0x5185f0`) adds a design under the name in the NAME box, as on NEW DESIGN, clears
     `0x90b080` and `0x958e80`, shows the strip and lists the designs again (`0x517cd0`).
   * To find out first: what leaving the tab asks, and what the list picks after CONFIRM.
   * In the port the tab reads the design from the empire (`main_screen::current_design_view`)
     and has no draft; `new_design_parts` and the panels work on `NewDesign::draft`.
   * The mark after an obsolete design's name is there already.
2. Small faults of drawing: the header line and the black tick of LOAD GAME and LOAD DEV PLAN
   (at y 389, x 107 to 116); the edges of the tabs UNREST and POPULATION CHANGES on the planet
   screen; Victory's grey headings for a victory that is off, its HISTORY drop-down and forced
   labour; a click on the PLANETARY heading lets the pick go; FIND IT lights its row; a filter
   that hides the picked planet drops the pick (`0x4c881b`); drop-downs scroll near their edges
   (`0x934d58`); "ETA: 0 turn(s)"; the bar of a star panel's list; a department's open panel
   slides shut as the department is left; no divider left of the AGENT INSERTION tab while the
   insertion panel is up.
3. RESUME GAME's LOAD GAME panel in MULTI-PLAYER SETUP. The computer's own orders on turn 1 and
   as an auto-run starts: PR 673 has QA's 314 and 315 (turn 1's figures), so read it first.
4. End Game's and the Combat Scheduler's lists: Up and Down should move the picked line; they
   only scroll.
5. The plan's rows 8.3, 8.5, 8.6 and 8.8 call some functions "not checked yet". Most have a
   verdict in `docs/parity/function-verdicts.tsv`; the notes can be cleared.

## Good to know

* `MOO3_RE/ency_order/live.py SCRIPT.py` runs a client window of its own on the turn 200 save and
  posts clicks, drags and keys to it alone. In `fix/`: `keys.py` (keys in lists), `drag.py` (the
  fleet drag), `corner.py` and `home.py` (the map pushed to its corners and back).
* Not watched in a running copy of the original, only read in its code: the keys in lists and
  ADD SELECTED's greying.
