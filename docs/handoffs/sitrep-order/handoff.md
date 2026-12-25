# Handoff: SitRep reports in the original's order (row 8.8), 2026-12-25

Status lives in [`docs/project-plan.md`](../../project-plan.md), row 8.8. The plan:
[`docs/plans/sitrep-order.md`](../../plans/sitrep-order.md). The order and how it was
found: [`docs/reverse-engineering/sitreps.md`](../../reverse-engineering/sitreps.md),
"The order of the list".

This file holds only the last thread's notes; each thread replaces it. The one
before (orders of the turn auto-run starts in, row 9.100) is in
[`docs/handoffs/auto-run-orders/`](../../handoffs/auto-run-orders/handoff.md):
its "Left" still stands, and so do the older handoffs it names.

## What this thread did

* The original never sorts the SitRep: it shows reports as its turn makes them. The
  port builds as the galaxy ages, the original right after the orders, so espionage
  came before construction.
* Each part of the turn now notes the original's step (`reports::Step`), and the
  turn's reports are put in that order at its end. No rule, dice, hash or save
  changed, so `PROTOCOL` stays.
* Construction goes planet by planet in the order the empire gained them; what
  military grants finish comes after.
* A new report: mark its step with `steps.at(...)` if the port raises it at another
  time than the original.

* Checked with the game files: three turns from the KLACKON turn 200 save tell the
  same reports as before with the same state hash, now in the original's order, and
  saves by the build before load.

## Left

* Disbands, landings, contacts, settled planets and leaders hired did not come up in
  those turns, so their places rest on the code and the tests.

* Disbands are not split by sector, as the port has no sectors.
* For QA: the kinds' order on turns the port plays. Expected within yellow:
  construction, espionage, unrest, senate.
