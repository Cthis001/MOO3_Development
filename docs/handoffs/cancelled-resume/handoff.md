# Handoff: CREATE GAME after a cancelled resume (row 4.12), 2026-12-26

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](../../project-plan.md). The handoffs before
([the turning cruiser](../turning-cruiser/handoff.md),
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

Plan and outcome: [`docs/plans/cancelled-resume.md`](../../plans/cancelled-resume.md).

* MULTI-PLAYER SETUP: CANCEL, LAN and IP Address forget the saved game picked with
  RESUME GAME, as the original's do (`0x4ef4e0`), so CREATE GAME makes a new game.
  CANCEL of a hosted game takes GAME PARAMETERS down too. The port's own fault; the
  original has none here.
* The bytes in which two players' saves of one game differ are no fault: the player's
  own empire, and after a rejoin the connection's number
  ([`save-format.md`](../../decisions/save-format.md)).
* No turn rule, save version or `PROTOCOL` changed.

## Left

* RESUME GAME in the original opens the LOAD GAME panel and takes the game's and the
  player's names from the save; the port lists the saves in the games box.
* The original greys CREATE GAME and RESUME GAME while IP Address is picked
  (`0x4efeb0`); the port leaves them on, so that a host for internet players can use them.
