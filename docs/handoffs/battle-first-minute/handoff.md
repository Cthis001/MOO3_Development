# Handoff: the first minute of a space battle (row 8.1), 2026-12-27

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](../../project-plan.md). The handoffs before
([an empire under very high taxes](../high-taxes/handoff.md),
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

[Plan](../../plans/8.1-first-minute.md), notes in
[combat-and-columns.md](../../reverse-engineering/combat-and-columns.md), "Formations" and "Damage
numbers". No rule and no network protocol changed: battles come out exactly as before.

* QA compared build 7c3575b. On main the first hit at Pinell (`KLACKON_Turn_0200.gam`, no orders)
  already came 3.3 to 10.5 seconds in, by the dice, against 12 in the original.
* A volley now shows one number, all that a task force's guns, a launch of missiles or a group of
  fighters took from what they fired at. At Pinell that is 7 to 285, nearly all red; it was 2 to 64.
* Ships of a task force stand in three circles, as in QA's picture of the original at 10:00, not in
  wedges.
* Whether the second task force is up or down from the first is the roll for the direction.

## Left

* Pinell in `qaB_landing_orig_t202.gam`, held with no orders, is won after 30 to 35 seconds; QA timed
  the original at 46 to 61. Here the fighters meet the base's at 12.7 seconds, reach the planet at 27.4
  and beat it in four volleys, 2.5 seconds apart. Not traced: how the original's fighters fly
  (`tSCAI_FighterIntercept`, `0x551a00`, `0x54fe50`, `0x5500c0`; they look for a target again only about
  every 2 seconds) and whether they stay within 2550 of a planet all the time. That is a rule, so it
  takes the next network protocol.
* When ships are lost, the original's others spread out round the circle again (`0x533127`,
  `0x530980`). Here they stay where they stood.
* The probe is still `MOO3_RE/detect968/tac_probe.rs`; outputs and pictures of this thread are in
  `MOO3_RE/first10`.
* The lists of [undetected ships](../undetected-ships/handoff.md),
  [launches at incoming fighters](../launches-at-incoming/handoff.md) and
  [computer-led fleets](../computer-led-fleets/handoff.md) still stand.
