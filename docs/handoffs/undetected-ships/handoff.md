# Handoff: undetected ships in space battles (row 9.68), 2026-12-27

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](../../project-plan.md). The handoffs before
([the Planets list's most people](../most-people-column/handoff.md),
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

[Plan](../../plans/9.68-detection.md), notes in
[combat-and-columns.md](../../reverse-engineering/combat-and-columns.md), "Who hides, and who is seen".
Network protocol 63, `PastRules::scouts_attack` for what was before.

* Visiting scouts were destroyed because they flew at the enemy. In the original scouts, transports,
  colony ships and outposts hide as missile ships and carriers do. They do now, and the `recur81`
  scouts get away in 26 of 48 dice (0 before; both got away in the original).
* Every task force starts a battle facing one fixed way, as in the original, not the star.
* In a battle somebody plays or watches, an enemy task force, orbital, missile or fighter can go out
  of sight. Nobody fires at it, and the battle screen shows no ship, outline, bar or name for it and
  does not find it under the pointer. Battles nobody watches have no such thing, in the original too.
* Sensors, ECM and cloaks do nothing in the original's space battles (its own bug); kept.
* `battle_compare` before and after is in the notes. A lone scout or colony ship now gets away more
  often than not, and in two of the long game's battles the original's did not.

## Left

* Missiles and fighters look for task forces and orbitals, not for each other.
* What the numbers 0.45, 0.55, 0.75 and 0.99 are that a task force is given as it starts
  (`0x46c410`, kept at `+0x48` and `+0x4c`) is not known. Scouts and transports get 0.75.
* The lists of [launches at incoming fighters](../launches-at-incoming/handoff.md) and
  [computer-led fleets](../computer-led-fleets/handoff.md) still stand, and that of
  [wars that have ended](../ended-wars/handoff.md).
* The probe for one battle is now `MOO3_RE/detect968/tac_probe.rs` (copy it to
  `crates/moo3-headless/examples/`). `LOG=1` with `FILM=1` prints where everyone is each second;
  a fourth argument plays by the rules before.
