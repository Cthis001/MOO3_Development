# Handoff: how computer-led fleets fight (row 8.1), 2026-12-27

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoffs before
([the space battle's controls and looks](docs/handoffs/space-battle-controls/handoff.md),
[**what is left outside space battles**, in order](docs/handoffs/outside-space-battles/handoff.md),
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

The computer's battle tactics ([plan](docs/plans/8.1-computer-tactics.md), network protocol
57; [`combat-and-columns.md`](docs/reverse-engineering/combat-and-columns.md), "How the
computer's fleets fight"). Code: `crates/moo3-sim/src/battle/tactics.rs`.

* Fire goes off on the original's 1.5-second ticks, at the target it would choose.
  **cthis's rule for 1.3 and 2.0** is firing as each weapon recharges: it is built and tested, and
  off (`tactics::FIRING`; plan rows 10.6 and 11.4). It is settled, not something to resolve.
* A battle is at one planet with its moons. A planet without a base is out of it from the start, one
  with a base keeps it going. Orbitals circle; a star's system ships are one task force that
  cannot retreat; a space base sends 70 fighters; missiles of a launch fly singly.
* Task forces that break off stop firing and run straight ahead.
* Against the original's saves: ships match at 557 of 746 battle stars (524 before), survivors
  631 (608), bases 696 (694). Pinell IV loses its space base as the original's.

## Left

* The scouts of `recur81` (turns 30 and 35, star 61) got away in the original and are destroyed
  here. The likely reason, not proven, is detection (row 9.68).
* A planet that has only a planetary shield is out of the battle from the start and keeps its
  shield. Whether the original's loses it (`0x526140`, `0x468970`) was not settled.
* Fighters do not return to their carrier; task forces stay one point, with no formation rings
  (rows 9.12, 9.13).
* For the battle's looks: a battle's map now holds only the planet fought at, in the middle, and its
  moons as pieces of side 0 with no ship. They stop movement and fire and are not drawn.
* Live comparison with the original waits for the Linux PC, which was off.
* Tools: `battle_compare` takes `MOO3_BATTLE_DICE=n` and `MOO3_BATTLE_PAST=1` (the earlier rules).
  The probe for one battle is `MOO3_RE/tactics81/tac_probe.rs` (copy it to
  `crates/moo3-headless/examples/`).
* `cargo test -p` for one crate rebuilds everything. Build once with `cargo test --release
  --workspace --no-run` and run the programs it lists.
