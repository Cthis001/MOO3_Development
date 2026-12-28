# Handoff: a space battle seen up close (row 8.1), 2026-12-27

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](../../project-plan.md). The handoffs before
([a busy player is not dropped](../busy-player-kept/handoff.md),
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

[Plan and outcome](../../plans/8.1-battle-close-up.md), notes in
[combat-and-columns.md](../../reverse-engineering/combat-and-columns.md), "Which shots are shown",
"Fighters over their target", "The end" and "In the port". Drawing only: no turn rule, save or network
protocol changed.

* **Explosions and beams.** The original does not draw every shot, as was read before. A few stand for all
  a ring's, one by one over two seconds, between ships picked at random (`volleys.rs`).
* **The white and pink spokes** were the port's own line for shots without a look. Fighters' shots have
  one, in their own weapon table: the red and blue beams.
* **Fighters over a fleet** open out from 200 to 2,000 units round their middle and criss-cross it, so
  their beams come from every side (`swarm.rs`).
* **The wheel**, in a battle and on the galaxy map: a notch lasts a number of the original's drawn frames,
  so it depends on the computer. PR 694 took 60 a second. The original draws about 40, under Wine and in
  a copy on Windows; the port now goes by that (`hotkeys::DRAWN_FRAME`).
* **DEFEAT!** is dark red, VICTORY! dark green, a draw dark yellow.

## Left

* At Tania the original still shows somewhat more beams at one time (5 to 10, here 2 to 6). Not explained.
* There the original's enemy fighters open out over the fleet 18.6 to 22 seconds into the battle by its
  clock, the port's at about 14. Where fleets start was not compared.
* A missile launch is drawn as one missile; the original draws each.
* How long fighters take to open out and close up (a second) is the port's own.
* Scripts in `MOO3_RE/closeup81`: `live.py` with `ptania.py` or `pend.py` films the port at Tania,
  `orig.py` with `mapload.py`, `endturn.py`, `tania.py` or `starttania.py` a copy of the original,
  `wing.py` and `wan.py` read its fighters' places. The copy was deleted; make a new one from the
  install, never play the install itself.
* The lists of [a busy player is not dropped](../busy-player-kept/handoff.md),
  [TURNS REMAINING](../research-turns-remaining/handoff.md),
  [what a planet finishes fights that turn](../tania-strength/handoff.md),
  [Tax Income after END TURN](../tax-income-after-turn/handoff.md),
  [when fighters leave](../first-launch/handoff.md) and the handoffs they name still stand,
  but for what a wing does over its target.
