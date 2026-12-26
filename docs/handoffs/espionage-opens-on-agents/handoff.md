# Handoff: which list ESPIONAGE opens on (row 7.14), 2026-12-26

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](../../project-plan.md). The handoffs before
([the star under the pointer](../star-under-the-pointer/handoff.md),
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

QA found Personnel's ESPIONAGE tab open on LIST OF SPIES in the port and on AGENTS IN THE
FIELD in the original ([plan](../../plans/espionage-opens-on-agents.md)).

* The original makes the page anew each time the screen or the tab opens, on AGENTS IN THE
  FIELD, with the first spy picked. The port kept the last list for as long as the program
  ran, and a SitRep's link to a spy opened LIST OF SPIES. Both now do as the original.
* The link's spy is picked only when LIST OF SPIES is opened next, and by the wrong number,
  so as a rule no spy is picked (bug 197, kept). This was read in the program, not watched.

## Left

* Bug 197 watched in the original: follow a spy's link, then open LIST OF SPIES. Nothing
  should be picked, with the figures at 0, until a line is clicked.
* Other screens' picks also last as long as the program in the port. In the original a page
  is destroyed when its tab shuts, so anything not kept in a global starts again. Not checked
  for the other screens.
