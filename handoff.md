# Handoff: Regional Zoning and the room on unowned planets, 2026-12-24

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoff before is
`git show 1d001b0:handoff.md` (scroll bar thumbs, game menu); what it and the
ones it names list as left, next or for the next QA still stands.

## What this thread did

Plan: [`docs/plans/9.32-empire-zoning.md`](docs/plans/9.32-empire-zoning.md).
Rules: `ui-layouts.md`, "Empire policies"; `planet-governor.md`, "Zones";
`population.md`, "In the planets list".

* Regional Zoning is a policy of each empire (`Empire::zoning`), set by a click
  (`Command::SetZoning`, tag 125) and read from original saves. The planet
  governors follow it by the original's rules, so a loaded game whose person has
  Specialized or Balanced plays differently from before.
* The Planets list gives planets nobody owns the room they have for the viewer's
  people, not 0 (`GameState::planet_room`).
* Network protocol 19, save version 17. Games where every empire is Natural hash
  as before.
* Development Plans LOAD and SAVE and the research forecast came with PR 508.

## Checked with the original's data

* The KLACKON turn-200 save opens on Specialized; clicks on the buttons and
  their labels change it.
* Four unowned planets of a turn-1 game (Unuk I to IV: 48, 24, 29, 36) show the
  figures of the original's own picture of that save.
* `driver.sh compare` on autosaves 196 to 200: no count got worse, a few got
  better, but the player's balance is up to 8% further off in total. Not traced.
* Not tried: a turn played after changing the zoning, and saving and loading a
  development plan in the window.

## Left

* 9 of the 25 install-gated `original` tests fail on the turn 196 to 198
  autosaves now in the install, on main as here. Cause unknown.
* A planet special shows as "-" without a name (Yhe II, seed 2, turn 1), seen
  before PR 520, which may have mended it.

* Forced labour's Allowed and Disallowed (empire setting 3, `+0x1fc`) is not in
  the sim; the radio only shows Allowed.
* The Planets list's VIEW BY has only Dominant; the original's room follows the
  species picked there.
* Colony ship and AI lookups (`PlanetLists::new`) still add the asking empire's
  `MaxPop` on planets nobody owns; the original does so for the Guardian only.
