# Handoff: what turns by itself, and memory on software drawing (row 7.14), 2026-12-27

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](../../project-plan.md). The handoffs before
([double clicks on a slow computer](../../handoffs/slow-double-clicks/handoff.md),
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

Both leftovers of the double click work ([plan](../../plans/parts-that-turn.md)).

* A step of a turning part (the Planets list's marker, a selected star's ring, the ship
  designer's model, a system's sun and picked ring, a planet's ball) draws only that part
  anew (`turning.rs`, `Frame::turn`). It laid out the whole screen before. In a 3840x2054
  window the marker went from 0.8 of a processor core to 0.07.
* Memory did grow without end, but only when one drawing takes over a second (software
  drawing in a very large window): wgpu gives up waiting for the window after a second and
  the next drawing was handed over anyway. `Renderer::catch_up` lets two wait at most.
* The treasury's pulse while in debt draws only its figure anew, and a talking ambassador only
  their picture (0.8 of a core to 0.2 at 3840x2054).
* A picture that did not change keeps its texture from one layout to the next.

## Left

* For the space battle work: a battle being watched is laid out whole every 40 ms
  (`play_battle`), 0.55 of a core and a steady 500 MB in a 3840x2054 window on the graphics
  card. It is not the same small change: `Hud::battle_pictures` makes one picture of the
  whole window on the processor and nearly all of it differs each step. What could be spared
  is the shelf below, which is laid out again with it; the rest needs the battle drawn on the
  graphics card.
* ORBITAL ATTACK and a landing's planet (`play_siege`) lay out whole every 40 ms as well, for
  the globe and the count of people. The globe could be a turning part like the planet
  screen's ball; the count is words that change. Read in the code, not measured.
* The blinking SITREP button and chat tab (once a second) and the text cursor (twice a
  second) lay out whole too, which is little. None of these piles up memory any more.
* A part that is cut at an edge, faded or shown twice the same is not found by `turning::find`
  and is laid out as before. None was met on the screens looked at.
* Checked on Windows, with the graphics card and with Windows' software drawing. Not checked:
  the Linux PC under Wine, ORBITAL ATTACK, and battles on software drawing.
* In a 3840x2054 window software drawing takes over a second a picture whatever shows, and a
  panel's slide takes some eight seconds.
