# Handoff: the still cruiser and the name box's cursor (row 7.14), 2026-12-25

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](../../project-plan.md). The handoffs before
([rebel planets](../rebel-planets/handoff.md),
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

Plan and outcome:
[`docs/plans/turning-cruiser-and-cursor.md`](../../plans/turning-cruiser-and-cursor.md).

* MILITARY INFO's SPACE tab: a picked ship turns, 40 degrees a second, tilted as
  the original's. The layout has it still; the game sets the figures itself
  (`0x57affa`).
* The empire name box starts with the race's name and the space the original's strings
  end it in, so the cursor stands a space after it, here and in RACE PICKS. The rule
  for the cursor (PR 628) was right and has not changed.

## Left

* The original keeps that space in the empire's name for good (its saves are called
  `KLACKON  Turn 0200.gam`). The port cuts it off when the race is chosen, on purpose: it
  shows only as a doubled space in sentences and file names.
* The original selects the whole name when CHOOSE RACE opens (`0x4276d0`, slot `0xb4`)
  and in SAVE GAME (`0x44a620`). The port has no selected text in any box. Not seen
  in the running game.
