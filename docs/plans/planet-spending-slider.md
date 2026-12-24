# Plan of execution: the planet's spending sliders change its figures (row 9.24)

Goal: moving a spending slider on the planet screen changes the figures the
original changes, and the turn spends by the new share. Evidence: QA copy B
round 31 item 119 (build 40ec0b2, KLACKON turn 200, no turn played, Achird I,
military slider to the middle).

| Figure | Before (both) | Original after | Port after |
|---|---|---|---|
| Production | 2681 | 26959 | 2681 |
| Pollution | 3034 | 32125 | 3034 |
| Expenses | 6870 | 60.2k | 6870 |
| Ending bank | 108.4k | 55.0k | 108.4k |
| Production Points | 1583 | 4421 | 1583 |

Cause, from reading the code (to be proven by a failing test): the client keeps
the order in its list until TURN. The sliders and build queues read the list
(`spending_share`), but `revenue`, `planet_spending` and `research_points` read
the planet's stored shares, on both ECONOMICS panels, the figures above them
and the star system screen.

Rules: trace before changing; a failing test before the fix; keep the
original's bugs; no sim rule changes unless step 2 shows the turn is wrong.

1. **Trace** in the exe: what order 6 does the moment the slider moves (is it
   applied to the planet at once; does it move the other shares), and which
   figures are worked out again: the planet's (`0x576ac0`, `0x577470`), the top
   bar's production points (`0x450220`; QA's pictures show 19.6k before and
   after). Same question for the tax rate and the gift box, which take the
   same path.
2. **Turn effect.** A test that orders a new military share, plays a turn and
   checks that the stored share, the money and the build points follow it, and
   that Planet Econ AI does not put it back in the same turn.
3. **Fix.** One function gives the planet as the queued orders leave it
   (shares, and tax rate and gift if step 1 says so). Everything that shows
   that planet's money uses it: both ECONOMICS panels, Production Points and
   Research Points, the star system panel, the Planets list's turns left.
4. **Check** on the KLACKON turn 200 save: the table above for Achird I, then
   one turn played with the share set. Also a slider moved back restores the
   first figures.
5. fmt, clippy, tests, save-gated tests if the sim changed; `ui-layouts.md`,
   row 9.24, this file's Result, handoff; one PR.

Not in scope: the slider reading 4% against 5% before any change (item 119c),
unless the cause turns out to be the same; the top bar's known 18.8k against
19.6k.
