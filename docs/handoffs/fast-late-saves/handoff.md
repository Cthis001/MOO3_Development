# Handoff: late saves load quickly (row 7.1), 2026-12-25

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](../../project-plan.md). The handoffs before
([the opening movies](../../handoffs/startup-movies/handoff.md),
[resizing the window](../../handoffs/window-resize/handoff.md),
[SHIP DESIGN's ship](../../handoffs/ship-design-preview/handoff.md),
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

Plan and outcome: [`docs/plans/fast-late-saves.md`](../../plans/fast-late-saves.md). How it
works and what to mind when the state changes:
[`save-format.md`](../../decisions/save-format.md), "Stored states".

* Loading played every turn of the game again: 88 seconds for QA's turn 230 autosave, and
  the time grows faster than the turns. A save now also holds the state before its last
  turn, and loading plays that turn alone: under 10 seconds for the same game on a busy PC, of which a new game takes most.
* The orders are still the save. A stored state that does not fit (an earlier build's save,
  a changed state, a damaged file) is passed over and every turn is played again, as before.
* Late saves are 2 to 4 MB instead of 4 KB. The small save is written at once and a
  thread puts the state in after.
* A window opens at once with `--load` and shows the turn a long load is at.
* A player who comes back into a network game, and a resumed game, get the stored state too.
  Until now a player coming back into a long game was silent for longer than the 15 seconds
  the host waits.
* Save version 22, network protocol 44. Older saves load as before.

## Left

* A save made by an earlier build is slow the first time, until it is saved again or a turn
  is ended. The same holds for the first load after a build that changed the state.
* Coming back into a long network game was tested with short games on one machine, not
  with a late one on two.
* The turns themselves still take 0.4 to 1 second each late in a large game.
