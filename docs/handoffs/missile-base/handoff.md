# Handoff: how strong a planet's missile base is (row 8.1), 2026-12-27

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](../../project-plan.md). The handoffs before
([the star map's place](../map-place-and-presses/handoff.md),
[a loaded save's colonies](../loaded-colonies/handoff.md),
[words at the original's height](../word-heights/handoff.md),
[a space battle seen up close](../battle-close-up/handoff.md),
[a busy player is not dropped](../busy-player-kept/handoff.md),
[TURNS REMAINING on the Research tab](../research-turns-remaining/handoff.md),
[what a planet finishes fights that turn](../tania-strength/handoff.md),
[Tax Income after END TURN](../tax-income-after-turn/handoff.md),
[when fighters leave in a space battle](../first-launch/handoff.md),
[SURVEY's second look in the window](../survey-in-the-window/handoff.md),
[long words in boxes](../long-words-in-boxes/handoff.md),
[visiting scouts get away](../visiting-scouts/handoff.md),
[unrest words, Escape on Ship Design and box limits](../unrest-words-and-box-limits/handoff.md),
[Alzirr's most people a turn after loading](../remembered-limits/handoff.md),
[shots behind nearer ships in a battle](../shots-behind-ships/handoff.md),
[SURVEY's second look](../survey-second-look/handoff.md),
[how long a planet holds out](../planet-holds-out/handoff.md),
[how a space battle looks](../battle-looks/handoff.md),
[which random events come](../random-event-counts/handoff.md),
[the ship design list and the row words sit on](../design-list-scrolling/handoff.md),
[the first minute of a space battle](../battle-first-minute/handoff.md),
[an empire under very high taxes](../high-taxes/handoff.md),
[keys in the boxes the player types in](../typing-boxes/handoff.md),
[undetected ships in space battles](../undetected-ships/handoff.md),
[the Planets list's most people](../most-people-column/handoff.md),
[random events are told](../random-events/handoff.md),
[planet, fleet and spy screens](../planet-fleet-spy-screens/handoff.md),
[a new game's early economy](../early-economy/handoff.md),
[wars that have ended](../ended-wars/handoff.md),
[AUTO-BUILD with Stealth ticked](../auto-build-keeps-parts/handoff.md),
[**launches at incoming fighters**](../launches-at-incoming/handoff.md),
[a new game's first turn](../new-game-staffing/handoff.md),
[the planet and moons of a space battle](../battle-moons/handoff.md),
[**what is left outside space battles**, in order](../small-differences/handoff.md),
[**computer-led fleets**](../computer-led-fleets/handoff.md),
[the space battle's controls and looks, first part](../space-battle-controls/handoff.md),
[what was left outside space battles](../outside-space-battles/handoff.md),
[parts that turn](../parts-that-turn/handoff.md),
[double clicks on a slow computer](../slow-double-clicks/handoff.md),
[a saved SitRep's wording](../saved-sitrep-wording/handoff.md),
[clicks on planets](../planet-list-clicks/handoff.md),
[the bombardment screen](../bombardment-screen/handoff.md),
[a spy's link](../spy-link-picks-a-line/handoff.md),
[the ground battle's screen](../ground-battle-screen/handoff.md),
[which list ESPIONAGE opens on](../espionage-opens-on-agents/handoff.md),
[the star under the pointer](../star-under-the-pointer/handoff.md),
[where texts break](../text-breaks/handoff.md),
[the landing at Pinell](../landing-at-pinell/handoff.md),
[when CONFIRM DESIGN is grey](../confirm-design-grey/handoff.md),
[Stealth designs](../stealth-auto-build/handoff.md),
[what the item panels open on](../engines-panel-opening/handoff.md),
[landing with no troops left](../landing-without-troops/handoff.md),
[the Senate's percent signs](../senate-percent-signs/handoff.md),
[the long game's money](../long-game-money/handoff.md),
[FOREIGN MATRIX](../matrix-declared-wars/handoff.md),
[an empire fallen to revolt](../empire-fallen-to-revolt/handoff.md),
[AUTO-BUILD](../auto-build-capacity/handoff.md),
[the Finance figures](../finance-figures/handoff.md),
[the computers' wars and spies](../computer-wars-and-spies/handoff.md),
[CREATE GAME after a cancelled resume](../cancelled-resume/handoff.md),
[the turning cruiser](../turning-cruiser/handoff.md),
[rebel planets](../rebel-planets/handoff.md),
[sliding panels](../sliding-panels/handoff.md),
[the menu screens](../menu-small-differences/handoff.md),
[parity floors](../parity-floors/handoff.md),
[the weight of the text](../text-weight/handoff.md),
[the encyclopedia's lists](../encyclopedia-lists/handoff.md),
[late saves](../late-saves/handoff.md),
[the opening movies](../startup-movies/handoff.md),
[resizing the window](../window-resize/handoff.md),
[the turning ship](../ship-design-preview/handoff.md),
[a planet taken by invasion](../conquered-planet/handoff.md),
[os error 997](../net-os-error-997/handoff.md),
[computer players' races](../computer-players-races/handoff.md),
[attacks and relations](../attacks-and-relations/handoff.md),
[scrolling panes](../scroll-pane-heights/handoff.md),
[building names](../building-tag-names/handoff.md),
[the Senate's start](../senate-start/handoff.md),
[orbital stations](../orbital-details/handoff.md),
[a lost defence](../lost-defence-sitrep/handoff.md),
[star names](../star-names-lost-contact/handoff.md),
[stray marks](../diplomacy-stray-marks/handoff.md),
[the gift's message](../gift-message/handoff.md),
[battles called off](../called-off-battles-network/handoff.md),
[the wheel](../wheel-distance/handoff.md),
[first contact](../first-contact/handoff.md),
[DEA figures](../dea-output-figures/handoff.md)) still stand for
what they list under "Left", as do the older ones they name.

## What this thread did

[Plan and outcome](../../plans/8.1-missile-base.md). Network protocol 70; the old rules stay for saved
games (`PastRules::before_volleys`).

* At Tania on the KLACKON turn 202 save the enemy now loses 15 of 180 ships on average over 48 dice
  (36 before). The original lost 13 on average in 14 battles, 1 to 18.
* A volley (guns, missiles or fighters) picks all its targets before any of it lands, so some of it
  is spent on ships already lost.
* **Ganging up does count in the original.** Our notes said it did not. A ship two or more enemies
  are after hits 0.7 times as often, one nobody is after from further away. Each side lists who is
  after whom every five seconds; in over a fifth of battles a side never does, by a slip of the
  original's that the port keeps (bug 86).
* The base itself was right already: 30 missiles, their damage and their reload.

## Left

* Task forces marked to disband still fight one more battle in the port; the original disbands them
  before the battles.
* Ships do not close up after losses.
* How long Tania's battle lasts: 45 seconds on average now (55 before), the original's 46 without
  the wait for a side's last look, so the port may still be a few seconds short. QA timed 61 to 65
  in the original; its earlier times had the wait for VICTORY in them. Compare many battles, not
  one: the base launches once (about 35 seconds) or twice (50 to 60).
* `MOO3_RE/mbase` has the scripts: `runs.py SEEDS...` fights Tania in a copy of the original with other
  dice, `rec.py` and `rec2.py` read its battle and the lists from memory, `asm86.py` disassembles.
  `orig.py` needs a fresh copy of the install in `mbase/orig`; the copy was deleted to save space.
* The list of [the star map's place](../map-place-and-presses/handoff.md) and the
  handoffs it names still stand.
