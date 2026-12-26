# Handoff: the menu screens' small differences (row 7.14), 2026-12-25

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoffs before
([the encyclopedia's lists](docs/handoffs/encyclopedia-lists/handoff.md),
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

Plan and outcome:
[`docs/plans/menu-small-differences.md`](docs/plans/menu-small-differences.md).

* A text box's cursor is the original's thin black line, half a second on and
  half off, in every box of the game. CHOOSE PLAYER RACE, RACE PICKS, SAVE GAME,
  SAVE DEV PLAN and START NEW GAME's auto-run box show it, and take typing, only
  after a click in the box; a click elsewhere ends it. A click puts it at the
  letter clicked.
* Multi-player Setup: SEND MESSAGE is grey until the box has words and a game is
  hosted or joined. The chat pane has no scroll bar while its lines fit.
* Looked at and right already, so QA need not report them again: the last IP
  address (kept on BACK and REQUEST JOIN; QA's port had none yet), the volume
  bars' colours in GAME OPTIONS (lit and unlit bars match; most likely the two
  copies had different volumes set), LOAD GAME's frame (white from 78, dark
  border from 68, as the original's SAVE GAME), Master's Notes (on in a fresh
  install).

## Left

* **Text weight, every screen.** The port's bold condensed text is not bolder:
  at 800 by 600 it has 10 to 13% less ink than the original's (AVAILABLE GAMES
  453 against 519, MUSIC VOLUME 409 against 458), with softer edges and up to a
  pixel lower and further right, which can read as heavier. The likely cause:
  the original draws a text at four times its size and halves it twice
  (`0x75d610`), while `Image::from_spaced_text` draws the outlines at the shown
  size. How the original's halving weighs its pixels is not traced. It touches
  every text, so it was left for a thread of its own: PR 631.
* Ctrl+S opens the original's SAVE GAME with the whole name selected, so typing
  replaces it (`0x44a620`). The port gives the box the focus with the cursor at
  the end; it has no selected text.
* In the original a click on IP Address or CREATE GAME gives no box the focus;
  the port still puts it in the first one.
* LOAD GAME's header: its white top line starts at 116, not 107, with a black
  tick at its left end (also in
  [small screen gaps](docs/handoffs/small-screen-gaps/handoff.md)).

Code the game never runs is noted where it was found, and is not listed
above. (`0x6b6aa0` was once given here as an example. It is not dead:
the decompiler loses its caller, and it weighs where a region's growth
settles. See rows 37 and 38.)
