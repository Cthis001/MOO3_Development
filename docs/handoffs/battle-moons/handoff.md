# Handoff: the space battle's controls and looks (rows 8.1, 9.29), 2026-12-27

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](../../project-plan.md). The handoffs before
([**what is left outside space battles**, in order](../../handoffs/small-differences/handoff.md),
[**computer-led fleets**](../../handoffs/computer-led-fleets/handoff.md),
[the space battle's controls and looks, first part](../../handoffs/space-battle-controls/handoff.md),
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

cthis, 2026-12-26: "any delay of the plan on 9 and below remove and proceed". This thread took
the battle screen a player sees and uses; the battle's rules were the thread before this file's.

* PR 669: several task forces picked, orders by right click, the camera's keys and following,
  groups, the battle's key table and cursors ([plan](../../plans/battle-controls.md)).
* PR 671, 675 and 678: SYSTEM VIEW ([plan](../../plans/scheduler-system-view.md)). It picks the
  planet to assault, does not show who will win, has the PLANET FORCES box and no orbit lines,
  and its button is grey until a row is pressed. It opens on the original's planet at Pinell.
* PR 674: a battle costs less to draw, no stars behind it, planets turn as the original's, a
  station has its race's icon ([plan](../../plans/battle-drawing.md)).
* The PR with this file: the planet a battle is at and its moons are drawn, whether they fight
  or not (`Film::globes`), at the original's sizes. Only a planet with a base has a health bar
  and can be picked ([`combat-and-columns.md`](../../reverse-engineering/combat-and-columns.md),
  "Planets").

Rows 9.14, 9.22, 9.26, 9.28, 9.29 and 9.43 are done. Nothing was missing for bombarding and
invading: the original has them on ORBITAL ATTACK only.

## Left

1. **Detection's screen part** (9.68). The rule comes first; nobody has it yet. Then
   the battle view hides a piece its viewer's side has not seen: its ships, outline, health bar
   and name, and the pointer and a box must not find it. Today both sides show everything.
2. **The original beside the port**: the purple clouds of the
   original's hits, a planet's turning, the station's icon and the moons. These were read in the code, not
   watched.
3. 8.1's row lists what else is left of the rules.

## Added later on 2026-12-27

* QA could not find the planet: the port lost short taps of the camera's keys (`HeldKeys` keeps
  them now). `xdotool key --delay 80` holds a key 40 ms and rests 40 ms. In the original a tap
  goes further where frames are slow, as it asks for the keys once a frame; do not copy that.
* The planet and a moon of Pinell IV were seen in the original since: same size, distance and
  colours as the port's. Which side of the map the fleets come from is chance in both games.

## Good to know

* TASK FORCES IN BATTLE lists only what is picked, so it is empty as a battle opens, in the
  original too. QA took that for a fault in a two-player battle; tried with two windows, both
  players pick their own task forces with a box or a click, and their orders count.
* While the scheduler is up the port's game has the turn's outcome in it already: anything new
  shown there must go by `Hud::before_battles`.
* A battle opens over the middle of the player's own task forces in both games.
* The rules still use one size for every planet (`PLANET_SIZE`); the drawing uses the body's own.
* Measure before and after a change to drawing. The first try here changed nothing: each
  drawing of the window counted as an event that asked for the next one, and the command
  panel's words cost more than the field.
* Playing still takes about half a processor core at 3834 by 2037: the field is drawn by the
  processor, 25 times a second.
* `MOO3_RE/battlectl/live.py EXE OUTDIR STEPS.py [client args]` runs a client window of its own
  off the screen and posts clicks and keys to it alone; `live/speed.py` prints processor time
  and memory, `live/s2.py` and `live/pz.py` try the controls. `k200.moo3save` with
  `--battle space` opens a battle.
* `cargo test -p` for one crate rebuilds everything here. Build once with
  `cargo test --release --workspace --no-run` and run the programs it lists.
