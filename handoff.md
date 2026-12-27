# Handoff: how a space battle looks (row 8.1), 2026-12-27

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoffs before
([which random events come](docs/handoffs/random-event-counts/handoff.md),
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

[Plan](docs/plans/8.1-battle-looks.md), notes in
[combat-and-columns.md](docs/reverse-engineering/combat-and-columns.md), "Planets", the hits' table and
"Held keys". No rule and no network protocol changed: battles come out exactly as before. It is the
looks half of QA item 332, which compared build 7c3575b.

* **Explosions.** They were already the original's pictures and sizes on main; QA's build was older and
  its pictures stop before the heavy fire. The small purple puffs are hits on shields and on fighters,
  and are in the original too. What did differ: they were drawn over the ships and washed them out.
  Ships now stand before their own explosion.
* **Wheel.** A notch zoomed too far when the battle was drawn seldom (a slow computer, Wine). It is
  now six whole sixtieths of a second each, 0.78 of the zoom, and quick notches do not add up.
* **Planets** stand on their heads, as in the original (its own bug, kept).

## Left

* Bolts, beams and missiles are still drawn over everything; the original tests depth for them too.
* Not timed under Wine: QA can check the wheel there against the original.
* To picture Pinell with its planet, load the turn 200 save without `--battle space`, choose Control
  Combat and Assault Planet (`MOO3_RE/battlectl/live/lk5.py`). With `--battle space` the planet is
  only blockaded and is not drawn. Its second battle, Amoont, soon has heavy fire
  on the player's ships (`lk7.py` beside it).
* What the [first minute of a space battle](docs/handoffs/battle-first-minute/handoff.md) lists under
  "Left" still stands: how the original's fighters fly, and rings closing up after losses.
