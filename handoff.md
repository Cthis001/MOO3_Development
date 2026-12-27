# Handoff: shots go behind nearer ships in a space battle (row 8.1), 2026-12-27

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoffs before
([SURVEY's second look](docs/handoffs/survey-second-look/handoff.md),
[how long a planet holds out](docs/handoffs/planet-holds-out/handoff.md),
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

[Plan and outcome](docs/plans/8.1-shots-behind-ships.md), notes in
[combat-and-columns.md](docs/reverse-engineering/combat-and-columns.md), "What hides a shot". Drawing
only: no rule, save or network protocol changed.

* Read in the original's code: it keeps how near each drawn point is, and bolts, beams and missiles are
  all hidden point by point by ships and planets nearer the camera. A bolt is as deep as the place it is
  at, a beam slopes from the one who fires to its target, a missile hides things as a ship does.
* The port does the same (`Canvas::near`, `Canvas::solid`, `model::Solid`, `Lens::depth`).
* The original's missile trails go behind every ship in the far half of the picture and in front of every
  ship in the near half, a fault of its own that is kept (`docs/original-bugs.md`, 201).
* Speed, one picture of a battle with 73 ships and fighters at 3834x2037: 30 to 35 ms, 26 to 30 before.

## Left

* Hits and explosions still go in front of or behind a whole ship, not point by point.
* The pieces of a lost ship and its shock wave are drawn over every ship. Not traced.
* A planet hiding a shot is covered by a test only; no picture of the port caught one.
* The original was read, not watched: no picture of it with a shot passing behind a ship was compared.
* Pictures of the port at a battle's shots, with the camera on them: `MOO3_RE/depth81/zz_depth.rs` (goes in
  `crates/moo3-client/examples`; `OUT SAVE scan ZOOM`, `BEAMS=1` turns every shot into a beam).
* The lists of [SURVEY's second look](docs/handoffs/survey-second-look/handoff.md),
  [how long a planet holds out](docs/handoffs/planet-holds-out/handoff.md),
  [how a space battle looks](docs/handoffs/battle-looks/handoff.md),
  [the first minute of a space battle](docs/handoffs/battle-first-minute/handoff.md),
  [undetected ships](docs/handoffs/undetected-ships/handoff.md),
  [launches at incoming fighters](docs/handoffs/launches-at-incoming/handoff.md) and
  [computer-led fleets](docs/handoffs/computer-led-fleets/handoff.md) still stand.
