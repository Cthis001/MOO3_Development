# Handoff: resizing the window leaves the map where it is (row 7.14), 2026-12-25

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](../../project-plan.md). The handoffs before
([the turning ship](../ship-design-preview/handoff.md),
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

Plan and cause:
[`docs/plans/resize-keeps-the-map.md`](../../plans/resize-keeps-the-map.md).

* The view was always kept on a resize. What moved it was the scroll at the
  window's edge: a pointer whose last place lay outside the smaller window
  counted as at its edge, and the map ran to the last star. Now such a pointer
  is at no edge, a resize forgets where the pointer was until it moves
  (`pointer_in` in `main.rs`), and a minimised window leaves the view alone.
* The zoom goes with the size the screen is shown at, as before: the same stars
  fill the map whatever the window's size.
* Looked at in the running client, turn 200: QA's sizes, minimise, maximise, a
  window as big as the screen (the game has no full screen of its own), a paused
  battle and SHIP DESIGN's ship. All stay put.

## Left

* This was played on Windows, with the pointer's places posted to the window;
  the old build then runs off as in QA's pictures. QA should repeat the sizes
  under Wine, and see there that the map still scrolls with the pointer at the
  edge. The probe could not show that scroll, in the old build either; the unit
  tests cover it.
* `MOO3_RE/resize/resize.py EXE OUT SCRIPT` opens a client window and resizes
  it (`b.py` QA's sizes, `m.py` minimise and maximise, `bt.py` a battle with
  `XARGS="--battle space"`, `sd.py` SHIP DESIGN). OUT needs `Settings.ini`.
