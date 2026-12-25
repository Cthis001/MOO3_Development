# Handoff: SitRep reports in the original's order (row 8.8), 2026-12-25

Status lives in [`docs/project-plan.md`](docs/project-plan.md), row 8.8. The plan:
[`docs/plans/sitrep-order.md`](docs/plans/sitrep-order.md). The order and how it was
found: [`docs/reverse-engineering/sitreps.md`](docs/reverse-engineering/sitreps.md),
"The order of the list".

This file holds only the last thread's notes; each thread replaces it. The one
before (Multi-player Setup, row 9.67) is in
[`docs/handoffs/ip-only-setup/`](docs/handoffs/ip-only-setup/handoff.md):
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

## Left

* Disbands are not split by sector, as the port has no sectors.
* For QA: the kinds' order on turns the port plays. Expected within yellow:
  construction, espionage, unrest, senate.
