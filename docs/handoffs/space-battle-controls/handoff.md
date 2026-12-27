# Handoff: the space battle's controls, speed and looks, 2026-12-26

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](../../project-plan.md). The handoffs before
([**what is left outside space battles**, in order](../outside-space-battles/handoff.md),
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

cthis, 2026-12-26: "any delay of the plan on 9 and below remove and proceed". This thread took
the battle screen a player sees and uses; the battle's rules are the thread "Match space battle
tactics to the original".

* PR 669: several task forces picked, orders by right click, the camera's keys and following,
  groups, the battle's key table and cursors ([plan](../../plans/battle-controls.md)).
* PR 671: SYSTEM VIEW picks the planet to assault. Protocol 55.
* PR 674, with this file: a battle costs less to draw, no stars behind it, planets turn as the
  original's, a station has its race's icon ([plan](../../plans/battle-drawing.md)).
* The PR after it: SYSTEM VIEW no longer shows who wins before the battle is fought. While the
  scheduler is up the port's game has the turn's outcome in it already: anything new shown
  there must go by `Hud::before_battles`.

Rows 9.14, 9.22, 9.26, 9.28, 9.29 and 9.43 are done. Nothing was missing for bombarding and
invading: the original has them on ORBITAL ATTACK only.

## Left

1. **Detection's screen part** (9.68). The rule comes first and is the tactics thread's. Then
   the battle view hides a piece its viewer's side has not seen: its ships, outline, health bar
   and name, and the pointer and a box must not find it. Today both sides show everything.
2. **The original beside the port**, once the Linux PC is on: the purple clouds of the
   original's hits, a planet's turning and the station's icon. These were read in the code, not
   watched.
3. 8.1's row lists what else is left of the rules.

## Good to know

* TASK FORCES IN BATTLE lists only what is picked, so it is empty as a battle opens, in the
  original too. QA took that for a fault in a two-player battle; tried with two windows, both
  players pick their own task forces with a box or a click, and their orders count.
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
