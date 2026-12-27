# Handoff: SURVEY's second look (row 7.14), 2026-12-27

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoffs before
([how long a planet holds out](docs/handoffs/planet-holds-out/handoff.md),
[how a space battle looks](docs/handoffs/battle-looks/handoff.md),
[which random events come](docs/handoffs/random-event-counts/handoff.md),
[the ship design list and the row words sit on](docs/handoffs/design-list-scrolling/handoff.md),
[the first minute of a space battle](docs/handoffs/battle-first-minute/handoff.md),
[an empire under very high taxes](docs/handoffs/high-taxes/handoff.md),
[keys in the boxes the player types in](docs/handoffs/typing-boxes/handoff.md),
[undetected ships in space battles](docs/handoffs/undetected-ships/handoff.md),
[the Planets list's most people](docs/handoffs/most-people-column/handoff.md),
[random events are told](docs/handoffs/random-events/handoff.md),
[planet, fleet and spy screens](docs/handoffs/planet-fleet-spy-screens/handoff.md),
[a new game's early economy](docs/handoffs/early-economy/handoff.md),
[wars that have ended](docs/handoffs/ended-wars/handoff.md),
[AUTO-BUILD with Stealth ticked](docs/handoffs/auto-build-keeps-parts/handoff.md),
[**launches at incoming fighters**](docs/handoffs/launches-at-incoming/handoff.md),
[a new game's first turn](docs/handoffs/new-game-staffing/handoff.md),
[the planet and moons of a space battle](docs/handoffs/battle-moons/handoff.md),
[**what is left outside space battles**, in order](docs/handoffs/small-differences/handoff.md),
[**computer-led fleets**](docs/handoffs/computer-led-fleets/handoff.md),
[the space battle's controls and looks, first part](docs/handoffs/space-battle-controls/handoff.md),
[what was left outside space battles](docs/handoffs/outside-space-battles/handoff.md),
[parts that turn](docs/handoffs/parts-that-turn/handoff.md),
[double clicks on a slow computer](docs/handoffs/slow-double-clicks/handoff.md),
[a saved SitRep's wording](docs/handoffs/saved-sitrep-wording/handoff.md),
[clicks on planets](docs/handoffs/planet-list-clicks/handoff.md),
[the bombardment screen](docs/handoffs/bombardment-screen/handoff.md),
[a spy's link](docs/handoffs/spy-link-picks-a-line/handoff.md),
[the ground battle's screen](docs/handoffs/ground-battle-screen/handoff.md),
[which list ESPIONAGE opens on](docs/handoffs/espionage-opens-on-agents/handoff.md),
[the star under the pointer](docs/handoffs/star-under-the-pointer/handoff.md),
[where texts break](docs/handoffs/text-breaks/handoff.md),
[the landing at Pinell](docs/handoffs/landing-at-pinell/handoff.md),
[when CONFIRM DESIGN is grey](docs/handoffs/confirm-design-grey/handoff.md),
[Stealth designs](docs/handoffs/stealth-auto-build/handoff.md),
[what the item panels open on](docs/handoffs/engines-panel-opening/handoff.md),
[landing with no troops left](docs/handoffs/landing-without-troops/handoff.md),
[the Senate's percent signs](docs/handoffs/senate-percent-signs/handoff.md),
[the long game's money](docs/handoffs/long-game-money/handoff.md),
[FOREIGN MATRIX](docs/handoffs/matrix-declared-wars/handoff.md),
[an empire fallen to revolt](docs/handoffs/empire-fallen-to-revolt/handoff.md),
[AUTO-BUILD](docs/handoffs/auto-build-capacity/handoff.md),
[the Finance figures](docs/handoffs/finance-figures/handoff.md),
[the computers' wars and spies](docs/handoffs/computer-wars-and-spies/handoff.md),
[CREATE GAME after a cancelled resume](docs/handoffs/cancelled-resume/handoff.md),
[the turning cruiser](docs/handoffs/turning-cruiser/handoff.md),
[rebel planets](docs/handoffs/rebel-planets/handoff.md),
[sliding panels](docs/handoffs/sliding-panels/handoff.md),
[the menu screens](docs/handoffs/menu-small-differences/handoff.md),
[parity floors](docs/handoffs/parity-floors/handoff.md),
[the weight of the text](docs/handoffs/text-weight/handoff.md),
[the encyclopedia's lists](docs/handoffs/encyclopedia-lists/handoff.md),
[late saves](docs/handoffs/late-saves/handoff.md),
[the opening movies](docs/handoffs/startup-movies/handoff.md),
[resizing the window](docs/handoffs/window-resize/handoff.md),
[the turning ship](docs/handoffs/ship-design-preview/handoff.md),
[a planet taken by invasion](docs/handoffs/conquered-planet/handoff.md),
[os error 997](docs/handoffs/net-os-error-997/handoff.md),
[computer players' races](docs/handoffs/computer-players-races/handoff.md),
[attacks and relations](docs/handoffs/attacks-and-relations/handoff.md),
[scrolling panes](docs/handoffs/scroll-pane-heights/handoff.md),
[building names](docs/handoffs/building-tag-names/handoff.md),
[the Senate's start](docs/handoffs/senate-start/handoff.md),
[orbital stations](docs/handoffs/orbital-details/handoff.md),
[a lost defence](docs/handoffs/lost-defence-sitrep/handoff.md),
[star names](docs/handoffs/star-names-lost-contact/handoff.md),
[stray marks](docs/handoffs/diplomacy-stray-marks/handoff.md),
[the gift's message](docs/handoffs/gift-message/handoff.md),
[battles called off](docs/handoffs/called-off-battles-network/handoff.md),
[the wheel](docs/handoffs/wheel-distance/handoff.md),
[first contact](docs/handoffs/first-contact/handoff.md),
[DEA figures](docs/handoffs/dea-output-figures/handoff.md)) still stand for
what they list under "Left", as do the older ones they name.

## What this thread did

[Plan and evidence](docs/plans/survey-second-look.md). No turn rule changed, so no
network protocol.

* On an original save just loaded, SURVEY of a planet not the player's shows the
  original's first figure once and its later one from then on: Alahain-B I 66020,
  then 52488. A planet whose line was in view in the Planets list has the later
  one at once.
* Such a look never reaches the turn: the original plays it from a snapshot without
  the figure (read, not watched), and in the port the screens alone know of it
  (`Hud::ask_planets`). So network games stay in step.

## Left

* For QA in the original, on the KLACKON turn 200 save just loaded: Alahain-B I in
  view in the Planets list first, then SURVEY. By the program it reads 52488 at
  once.
* The seven planets of
  [the Planets list's most people](docs/handoffs/most-people-column/handoff.md)
  that QA did not list are still worth a look in the original.
* The lists of [how long a planet holds out](docs/handoffs/planet-holds-out/handoff.md),
  [how a space battle looks](docs/handoffs/battle-looks/handoff.md),
  [the ship design list](docs/handoffs/design-list-scrolling/handoff.md),
  [the first minute of a space battle](docs/handoffs/battle-first-minute/handoff.md)
  and the handoffs they name still stand.
