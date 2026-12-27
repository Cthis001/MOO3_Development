# Plan: an empire under very high taxes falls as the original's does (row 7.14)

QA (2026-12-27, item 323): the KLACKON turn 200 save with the empire's rate at 30% and the
systems' at 20%. The port makes about half the original's food and bank gain on turn 201, and
its empire falls two turns later.

## Steps

1. Replay the turns on main (`crates/moo3-sim/tests/high_taxes.rs`) over several dice.
2. Trace what still differs. **Found**: the original settles each planet's unrest in the last step
   of its star's turn (planet slot 358, `0x699150`, ends with slot 359, `0x699630`), after every
   empire's planets have worked and paid (`0x4ac190`). The port rolled it before they worked, so
   a region worked in its new state a turn too early.
3. A failing test, then the port's order changed: work, taxes, growth, unrest.
4. Earlier saves load: `PastRules::unrest_before_work`, the next network protocol, a kept save.
5. Replay again, `driver.sh parity`, notes, plan row, handoff, one pull request.
