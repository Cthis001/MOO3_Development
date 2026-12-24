# Handoff: Planets list figures and gifts from planets (row 9.65), 2026-12-23

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoffs
before are `git show e79e711:handoff.md` (military grants build),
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
* `spending::funding`, `planet_spending` and `military_points` clean up at the
  planet's own modifiers.

## Left

* Gifts are about a third above the original's at turn 200 (30,468 against
  22,896). Most of it is the forced labour's dice, which the port cannot
  match and the gift rule multiplies by 10. Planets' products also lean 1% to
  2% low, not explained; the plan file has the counts.
* Variaiale, an empire that broke away: the original leaves its technologies'
  `HFofGovt` out of its Heavy Foot. Not traced.
* Achird II's Mass Synthesizer shows 3 turns, the original 1 (2 before the
  pollution fix). The split code read so far agrees with the port's; cause
  not found.
* The finance adviser (`finance_ai.rs`) still cleans up at the empire's
  modifiers: the planet's own made the early saves slightly worse. Not
  explained.
* Military Maintenance is right for almost all computer empires but not for
  KLACKON; not traced (a person's orders are not in the saves).
* The food and minerals colours' rule is read but not ported.
* A game slows down a lot after turn 150: the soak's 400-turn game took 52
  minutes. Main is as slow at turn 170.
* `tests/original.rs`: nine tests fail with the install as it is, on main too.

## For the next QA

* Answered: at turn 200 the original's military queue lines of Achird I to IV
  say 4, 5, 2 and 19 turns; the port says 4, 5, 2 and 18. Achird IV's one turn
  is not explained.
* At turn 201 the port now gives gifts of 34,590 (the original 24,347) and an
  Imperial Tax of 46,791 (47,306).
