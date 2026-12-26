# Handoff: both logos and the intro at the start (row 6.7), 2026-12-25

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoffs before
([resizing the window](docs/handoffs/window-resize/handoff.md),
[SHIP DESIGN's ship](docs/handoffs/ship-design-preview/handoff.md),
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

Plan and outcome: [`docs/plans/startup-movies.md`](docs/plans/startup-movies.md).

* The start now plays the Infogrames logo, the Quicksilver logo and the intro
  (154 seconds). The port could always play them, but starting one movie threw
  away the rest of the queue. An ending movie behind a turn's movie was lost the
  same way, and now plays.
* Escape, Space or a click skips one movie, not all, as the original's code does.
  From the first logo it takes three to reach the menu. Other keys do nothing.
* The Infogrames logo has the original's border instead of filling the window.
* The opening plays only when the game opens on the main menu. `--load`, `--play`,
  `--host`, `--join`, `--multiplayer`, `--battle`, `--screenshot` and
  the headless program do not wait for it. QA launchers that open the menu can add
  `--no-movies`.

The other movies in the original's folder are wired already (rows 5.10, 6.7):
`spaceending`, `fifth_x_win` and `Senatewin` for the three wins, `defeat`,
`senate_election`, and `first_x_` to `fifth_x_` for the Antaran X finds. Nothing
was changed about when they play, and none was watched in the game this time.

## Left

* Which mouse button skips a movie in the original was not traced (value 2 of
  mouse event kind 3 in `0x4c3c60`). In the port any button does.
* The sound was not listened to: the checks ran with `--mute`. The sound tracks
  decode, and are tested against FFmpeg (row 9.54).
