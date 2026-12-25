# Handoff: what a dead planet keeps (row 9.99), 2026-12-25

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoff before (queued
areas on a planet that changes hands) is in
[`docs/handoffs/queued-areas-planet-changes-hands/`](docs/handoffs/queued-areas-planet-changes-hands/handoff.md):
its one "Left" is settled here, and the older handoffs it names still stand.

## What this thread did

Plan and outcome: [`docs/plans/dead-planets.md`](docs/plans/dead-planets.md).

* A dying planet loses no areas or buildings in the original. The bombardment
  before it strips them, and strips planets that live on too. The port was right,
  and its own bombardment leaves dead planets just as bare.
* Two gaps found in the same function (`0x6a2c40`), now closed: a planet that
  leaves its owner for any reason loses its orbitals, and one taken in a ground
  battle has its queues emptied.
* `PROTOCOL` is 31 (30 is #576's); `PastRules::before_lost_orbitals` keeps the old
  way for turns of older saves.

## Left

* Forced labourers in the areas of a planet that dies out go at once in the
  original (`0x6c16a0`, `0x669d80`) and at its next star turn in the port. Nothing
  uses them in between, so it was left.
* A revolt's damage comes after the planet turn's clean-up in the original, so what
  it destroys on a planet lost that same turn stays there marked destroyed. Read
  from the code, not seen in a save; the port takes it away at once.
* QA could show the orbitals: give away a planet with orbitals and look at its star
  the turn after. They are gone, and the giver no longer has them.
