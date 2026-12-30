# Handoff: a planet's Tax Rates box is rounded once (row 7.14), 2026-12-30

## What this thread did

[Plan and outcome](../../plans/tax-box-rounding.md). Rosa IV on `gs27o.gam`, just loaded, read 21% in the original and 22% in the
port. A drawing fault of the port's, mended; no turn rule and no protocol number.

* The rate is the same in both games: the viceroy moves it from 20.6% to 21.5% as the turn opens, kept as 21.4996%.
* The original rounds it once, to 21%. The port rounded to thousandths first (215) and then again, to 22%.
* The tax arrows go from the figure in the box, so they were a percent off in the same places.

## Left

* What the older handoffs list under "Left" stands.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* A rate, share or level set in thousandths is kept cut to 1/65536, a hair under what was ordered. Round it once for a screen,
  from the kept figure. The Planets list does round to thousandths first and then cuts (`0x4cb270`); leave that one.
