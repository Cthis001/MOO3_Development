# Handoff: Planets list figures and gifts from planets (row 9.65), 2026-12-23

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoffs
before are `git show febd6ed:handoff.md` (the home battle that seemed to recur),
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

Plan and counts: [`docs/plans/planet-au-figures.md`](docs/plans/planet-au-figures.md);
write-ups: `ui-layouts.md`, "The AU, Unrest and Build Queue lines", and
`economy-turn.md`, "Planet gifts".

* The Planets list's AU line is the tax income that came to the planet, not
  the AU its economy made. Unrest is the worst region's, at least 0. Both
  queue lines name their first item and the turns it takes.
* The import reads which planet collects a system's tax. The port gave it to
  the first planet, so the right one looked poor and the gift rule, which
  keeps 10 turns of income back, sent far too much.
* The import reads last turn's beginning balance and gifts, so a game just
  loaded shows the original's ledger.
* `planet_money` (ignored test in `autosave_compare.rs`) compares each
  planet's money over consecutive saves; `MOO3_SHOW=1` prints every planet.
* The top bar's estimate leaves the planets' gifts out (+9587 at turn 200, the
  original's +9.6k); the LEDGER tab's net counts them.
* The Heavy Foot of Government counts an empire's systems, those it lost too,
  and the senate's laws give an empire nothing (original bug 125).
  Ignoring a law (`IgnoreLaw`) only brings the other members' resentment.
* Forced labourers count in government, military and recreation areas, so
  infrastructure, unrest and tax collection are closer everywhere.
* The capital's push (infrastructure, unrest) goes along off-road links and
  wormholes; military and recreation areas' along lanes and wormholes.
* `spending::funding`, `planet_spending`, `military_points` and the finance
  adviser clean up at the planet's own modifiers.
* Military Grants came in with #505 meanwhile; that port of it is the one kept.
  A queue asks for no more points than it has money; the finance adviser
  counts the building orders the governors gave the same turn. Treasuries
  exact in 21 of 76 empire turns (11 on main).
* An empire that broke away has none of its technologies' effects (original
  bug 130), so Variaiale's Heavy Foot is the save's on all turns but one.
* KLACKON's Military Maintenance was never wrong: from each save the port's
  figure is the saved one (397, 357, 334, 543, 577). It differs a turn on
  because the person's ship orders are not in the saves.

## Left

* Gifts are 5% to 15% off the original's (24,917 against 22,896 at turn 200).
  Most of it is the forced labour's dice, which the port cannot match and the
  gift rule multiplies by 10. The computers' products are about 1% low, not
  explained; the plan file has the counts.
* The food and minerals colours' rule is read but not ported.
* A game slows down a lot after turn 150: the soak's 400-turn game took 52
  minutes. Main is as slow at turn 170.
* `tests/original.rs`: nine tests fail with the install as it is, on main too.

## For the next QA

* Answered: at turn 200 the original's military queue lines of Achird I to IV
  say 4, 5, 2 and 19 turns; the port says 4, 5, 2 and 18.
* At turn 201 the port gives gifts of 27,719 (the original 24,347) and an
  Imperial Tax of 47,183 (47,306).
