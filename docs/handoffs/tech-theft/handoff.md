# Handoff: spies steal technology (row 9.93), 2026-12-24

Status lives in [`docs/project-plan.md`](../../project-plan.md).

## What this thread did

Plan and figures: [`docs/plans/tech-theft.md`](../../plans/tech-theft.md). Rule:
`spies.md`, "Technology theft".

* Theft was already in the port and happens at the original's odds: 80 of a science spy's
  250 mission balls. QA saw none because the port repeats a turn from the same save and
  orders, and with no orders the first theft from KLACKON comes on turn 208.
* The thief now hears of its theft (`StealTechS`), and no longer of a finished project.
* The lotteries of missions, talents, skills and scandals have no 0.2 threshold.
* Computers no longer pick a dead empire to spy on.

## For the next QA

* KLACKON turn 200, no orders, turns 200 to 210. These changes shift the dice, so the turns
  of the thefts may move; other orders give other thefts. Over ten turns expect 1 or 2
  thefts from KLACKON on average, and none in some games.
* Send a science spy to an empire that knows something KLACKON lacks. A theft reads "One of
  our spies has stolen the ... technology from the ... Empire".
* Measure with `spy_missions` in `autosave_compare.rs`.

## Left

* In the one original run measured (turns 201 to 205) more spies work in KLACKON than in the
  port's games: 2.2 a turn against 0.6. All spies abroad are near (9.6 and 8.2). One game is
  thin evidence; the original's saves are `unrest_t200_t205.zip` in the project's files.
  Next step: compare each sender's weights in `send_spies` on those saves.
* `original.rs`, `saved_events_rates_and_labourers_carry_on`, now fails on the real saves of
  turns 196 to 198 (not run by CI): 36 of 38 planets have the save's minerals, 94.7% against
  the 95% asked. It passed before the scandal lotteries lost their threshold, which shifts
  the later dice: star 90 planet 1 now misses beside star 134 planet 2. With 40 other seeds,
  old and new rules fell under 95% equally often (2 each), so most likely chance; what
  happens on star 90 planet 1 was not traced. The test is left as it is.
