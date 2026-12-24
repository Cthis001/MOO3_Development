# Handoff: five small drawing gaps (row 7.14), 2026-12-24

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoffs
before are `git show 47754ad:handoff.md` (Planets list figures and gifts from
planets),
`git show febd6ed:handoff.md` (the home battle that seemed to recur),
`git show e79e711:handoff.md` (military grants build),
`git show 0cf7f1a:handoff.md` (the Orion Senate over turns),
`git show 1beb248:handoff.md` (the SitRep's links finished),
`git show 3d571bc:handoff.md` (the Finance ledger),
`git show 33fa0da:handoff.md` (SitRep events and the High Council),
`git show 65d445e:handoff.md` (the Victory screen),
`git show 201aa30:handoff.md` (the ORION SENATE tab) and
`git show 8a1ec29:handoff.md` (QA round 15 screens): their "Left" and "For
the next QA" still stand, as do the older ones they name.

## What this thread did

Plan: [`docs/plans/fine-graphics.md`](docs/plans/fine-graphics.md); write-ups:
`ui-layouts.md`, "The lists' planet pictures" and "Slider bars", and
`3d-models.md`, "The orbital bases".

* Finance BUDGET: the slider amounts and TOTAL SPENT have commas.
* Buttons whose kind has bit 4 or 8 keep their corners and stretch only their
  middle. That mends the top bar's treasury piece and the SHIP DESIGN tabs,
  and touches buttons on nearly every screen.
* Technology: the school sliders are green up to the marker, and the marker
  sits where the green ends.
* The Planets list and the system screen draw planets as the original does:
  the small map with its clouds, evenly lit but for a darker right side.
* SHIP DESIGN shows an orbital base's own model, a textured mesh (`.QSM`).
* The treasury's digits were already the original's size.

## Left

* The planets' maps are picked by climate and the planet's number. The
  original draws lots and keeps the names in the save (`gam::Body.pictures`);
  the sim drops them, so a planet can show another map of its kind.
* Orbital bases show in SHIP DESIGN only: battles (row 9.14) still lack them.
  What the mesh's drawing flag `0x44` (`0x778d10`) does is not known.
* Four small button pictures are drawn over their rect where the original
  keeps their own size (`ui-layouts.md`, "Not done").
* `UISLDRBR` bars on other screens are not drawn yet (`View::bars`).
* What the last handoff left (gifts 5% to 15% off, the food and minerals
  colours, slow turns after 150, nine failing tests in `tests/original.rs`)
  still stands.

## For the next QA

* No picture of the original with an orbital base in SHIP DESIGN was at hand:
  compare its size, tilt, light and turning (Battle Cruiser, Orbital Star
  Base).
* Compare a system screen's planets, and the round-ended buttons of Personnel
  and the Foreign Office, with the original.
