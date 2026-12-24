# Handoff: Regional Zoning and the room on unowned planets, 2026-12-24

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoff before is
`git show a83be52:handoff.md` (save lists); it and the one before,
`git show acfa810:handoff.md` (FLEETS tab, whose "Next" is Pinell's Enemy
Strength, 37 against 19), still stand, as do the older ones they name.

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

## Left

* Forced labour's Allowed and Disallowed (empire setting 3, `+0x1fc`) is not in
  the sim; the radio only shows Allowed.
* The Planets list's VIEW BY has only Dominant; the original's room follows the
  species picked there.
* Colony ship and AI lookups (`PlanetLists::new`) still add the asking empire's
  `MaxPop` on planets nobody owns; the original does so for the Guardian only.
