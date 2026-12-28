# Handoff: small display differences from QA (row 7.14), 2026-12-27

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](../../project-plan.md). The handoffs before
([how strong a planet's missile base is](../missile-base/handoff.md),
[the star map's place and presses](../map-place-and-presses/handoff.md),
[a loaded save's colonies](../loaded-colonies/handoff.md),
[words at the original's height](../word-heights/handoff.md),
[a space battle seen up close](../battle-close-up/handoff.md),
[a busy player is not dropped](../busy-player-kept/handoff.md),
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

[Plan and outcome](../../plans/small-display-differences.md); how the original does it is in
[ui-layouts.md](../../reverse-engineering/ui-layouts.md). Only drawing changed: no turn rule and no new
protocol number.

* **HISTORY graph (QA 338).** It stood a turn too late. Now each turn shows the same snapshot as the
  original's, in whole unsmoothed pixels, so crossing lines hide each other instead of turning pink or
  white. Its numbers are in the thin font and its grid and white edges are where the original's are.
* **Frames (339).** Pictures the game sets at run time (portraits, emblems, SitRep icons) were stretched
  over their rect. They keep their own size as their layout says. The DIPLOMACY in-box's coloured frames lie over the
  portraits' own white edge.
* **FOREIGN OFFICE (340)** has one blank. **Technology matrix (341):** within a level known ones come
  first, then those being researched, then the ghosted. **PLANETARY INFRASTRUCTURE (342)** has no lines.
* **Words** are cut to a whole pixel across, stand by the width the original takes them to have, and the
  bottom tabs' and top bar's have their dark copy. On 18 screens at 800 by 600, 1154 words are exactly in
  place (634 before), of about 1200 that could be told.
* **Line hooks** (`CNSRLINE`) are moved and as long as the layout says, on every screen.

Not faults, nothing changed:

* **343:** the declaration of war has three wordings, drawn by chance (`DIPLO013` to `015`).
* **347:** the original keeps the picked row in the Planets list too, whatever way the player leaves.
* **SAVE GAME's name** has no spaces of its own at its end; a typed space is one space.

## Left

* When SAVE GAME asks before overwriting was not looked at: QA is still checking that.
* The encyclopedia's panel still stands 2 pixels left of the original's, words and all. Held buttons are
  still not drawn held.
* SHIPYARDS' FLEETS list: small light dashes stand at the foot of the black headings, between the columns.
  The original has none (seen side by side here; they were there before).
* A few words are a pixel off across: `SELECTED OPTION INFORMATION:`, `KLACKON ` with its blank at the
  end, TECHNOLOGY's title.
* Scripts: `MOO3_RE/small338` (`wordsx.py` compares words across and down, `ext2.py` fits text widths,
  `up.sh` and `orig.py` drive the original).
* The lists of [a planet's missile base](../missile-base/handoff.md), [the star map's place and presses](../map-place-and-presses/handoff.md), [a loaded save's colonies](../loaded-colonies/handoff.md),
  [words at the original's height](../word-heights/handoff.md) (but for words across and the dark
  copy, done here) and the handoffs they name still stand.
