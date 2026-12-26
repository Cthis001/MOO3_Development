# Handoff: SHIP DESIGN's turning ship and item panel (row 8.7), 2026-12-25

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoffs before
([a planet taken by invasion](docs/handoffs/conquered-planet/handoff.md),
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
[`docs/plans/ship-design-preview.md`](docs/plans/ship-design-preview.md).

* The turning ship had the right model, colours and light but was tilted and
  turned the wrong way, so another side of it showed. SHIP DESIGN, the planet's
  space forces and SHIP TASK FORCE draw it through the same code. Battles have
  code of their own and are unchanged.
* The picked line of a design's parts is one number for both tabs, and SELECTED
  ITEM INFORMATION keeps its words until a line is lit again. So the last part's
  details stay after CONFIRM DESIGN, and CURRENT DESIGNS opens on that line. On
  a design with fewer parts the old words stay (bug 182); QA should not report
  it.
* The item panel has no scroll bar while its lines fit.

## Left

* The light on ships in a battle is still the port's own guess
  ([combat-and-columns.md](docs/reverse-engineering/combat-and-columns.md)). The
  original's comes from `0x5a9ca0`: tables at `0x9d95c4` and `0x9db5c4` read by
  the ship's heading less `0x800`, a fixed height of -0.7, and direct and
  ambient light from `0x90c680` to `0x90c698`.
* On CURRENT DESIGNS the original's +, - and REMOVE ITEM seem to work and to
  light CONFIRM DESIGN (`0x90b080`). The port only picks lines there. Not traced
  to the end.

Code the game never runs is noted where it was found, and is not listed
above. (`0x6b6aa0` was once given here as an example. It is not dead:
the decompiler loses its caller, and it weighs where a region's growth
settles. See rows 37 and 38.)
