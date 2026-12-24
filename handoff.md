# Handoff: Planets list figures and gifts from planets (row 9.65), 2026-12-23

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoffs
before are `git show 65d445e:handoff.md` (the Victory screen),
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

## Left

* Gifts are still up to twice the original's: incomes are a few percent off
  and the rule multiplies that by 10.
* Planet upkeep is about a quarter low: the Heavy Foot of Government is worked
  out too low. Counting systems instead of planets comes close, not exact
  (`economy-turn.md`, "The Heavy Foot of Government").
* `spending::funding`, `planet_spending` and `military_points` use the
  empire's modifiers for a planet's pollution; the turn uses the planet's.
  This changes the turns shown on queues and the top bar's production.
* Achird II's Mass Synthesizer shows 2 turns, the original 1. Cause not found.
* Imperial Tax is about 2% low, following planets' gross product. Military
  Maintenance is right for almost all computer empires but not for KLACKON;
  not traced (a person's orders are not in the saves).
* The food and minerals colours' rule is read but not ported.
* `tests/original.rs`: nine tests fail with the install as it is, on main too.

## For the next QA

* In the original at turn 200, what turns do the military queue lines of
  Achird I to IV show? The port now shows 5, 6, 2 and 23 (it showed the turns
  already spent: 6, 2, 3 and 23).
* The top bar's estimate at turn 200 is now +31331, as it counts the gifts
  (was +9587). Compare it with the original's.
