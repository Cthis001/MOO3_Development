# Handoff: Planets screen, parts A to D (7.10), 2026-12-21

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in one place,
[`docs/project-plan.md`](docs/project-plan.md) (rows 7.10 and 5.10). The
previous handoffs: battle staging (8.1, 8.2), `git show 3d01db2:handoff.md`
(its open points on 8.2's landing order are still open); star panel (8.3),
`git show 3cb03f9:handoff.md`; Senate tab and SitRep wording (8.5, 8.6),
`git show 6678bcc:handoff.md`; QA report v16 (7.14), `git show a7455b6:handoff.md`.

## What this thread did

cthis asked for the planets screen first. Four parts, one commit each, all
in one PR (#465) because the thread may push only to
`claude/project-thread-4mcs1r`. No player build was made. Traces are in
`docs/reverse-engineering/ui-layouts.md`.

- **A, LOCATION map** (`7d731ca`): the original's background dust
  (`0x566900`, new `dust.rs`, the galaxy's `settings` now kept), the
  picked star's marker and name, glows 1.1 larger. No drag or zoom: the
  original's map takes no input in that mode.
- **B, planet information** (`ed7d771`): every field the sim supplies
  (fertility, shipyard, specials, production, test tubes, research points,
  DEA employment, productivity) and the REVENUE box as `0x576ac0` sums it
  (new `spending::planet_spending` with expenses by kind). Tax arrows send
  order 4 a percent at a time, 0 to 45%; Planet Econ AI sends order 72.
- **C, PLANETARY INFRASTRUCTURE** (`73a6d93`): the list of PLANETARY: and
  REGION n: with people, buildings, areas and zoned places; ADD TO REGION
  zones a place for the drop-down's kind (order 62), changes a planned
  place, or replaces an area of another kind (order 103); REMOVE THIS ITEM
  marks an area to be pulled down (order 2) or clears a place. Queued
  orders show at once.
- **D, build list** (this commit): CURRENT BUILD ORDER entries take a click
  to pick and a click on another to move the picked one there
  (`MoveBuild`, as the original's drop at `0x575b40`); with an entry
  picked BUILD ITEM reads SCRAP ITEM and removes it (`RemoveBuild`,
  `0x5750e0`); the lock `LckMltQR` sends `SetRepeat` (order 102,
  `0x576460`).

## How it was checked

- `driver.sh check` exit 0. Client tests with the install: 206 pass,
  including new checks for each part's orders being accepted by the sim.
- Before/after screenshots of the turn-100 autosave in
  `C:\Users\c_thi\MOO3_RE\planets1` (`after_loc*`, `after_info*`,
  `after_infra*`, `after_buildlist.png`).
- The sim's save-gated tests (`moo3-sim/tests/original.rs`) failed during
  this thread because cthis was playing the original and its
  `SaveGameFiles` autosaves changed mid-run; nothing in the sim's rules
  changed here (only a refactor of `production_points`). Rerun them with
  the original closed.

## Left open (next)

- Planets screen: RENAME, the ENVIRONMENT and DEMOGRAPHIC panels, the
  planets row on the list, `DEACnTmp` icons, terrain pictures, fertility
  icons and area outputs, REMOVE for buildings (orders `0x19`-`0x1b`), the
  build list's lock picture (its click works), right-click picking,
  UNSCRAP, details for a picked entry, security buildings in the list.
- cthis's wider ask: the 8.x verifications and the rest of their error
  list (plan section 5).
