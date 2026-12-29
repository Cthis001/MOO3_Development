# Handoff: areas in progress under INCOME SOURCES (row 7.14), 2026-12-28

Status lives in [`docs/project-plan.md`](../../project-plan.md).

## What this thread did

[Plan and figures](../../plans/income-sources-in-progress.md). Display only: turn rules, dice and network protocol are unchanged.

* **The small ECONOMICS panel lists every kind of area in progress** under INCOME SOURCES. QA's Ithkul save of turn 6 shows
  Government x 1 IP beside its four built rows, as the original does. Recreation had the same gap.
* Built government and recreation stay off the small panel, and spaceports off both, as in the original (`0x5780e0`).

## Left

* QA has not yet looked at the save again in a build with this.

## Traps

* A changed file moved into place with `mv` keeps its older time, and Cargo then builds without it: `touch` it.
* `MOO3_RE/income88/pic.sh EXE NAME clicks...` pictures a client on that save. `--click 731,522 --click 555,577
  --click 70,380,double` opens the home planet from the opening SitRep, by way of the PLANETS list.
