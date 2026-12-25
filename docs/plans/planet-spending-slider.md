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

## Result (2026-12-24)

Fixed in the client; no rule of `moo3-sim` changed.

**Trace.** Addresses and the sliders' own rules are in
[`ui-layouts.md`](../reverse-engineering/ui-layouts.md), "The funding sliders".
In short: the original's sliders hold whole AU (`0x958fb4`). Every change draws
the figures again from the sliders (`0x577470` calls `0x576ac0`; `0x5782c0`
for Production and Research Points), and order 6 is sent as the screen closes
(`0x578ba0`), where it is applied at once (`0x572060`, `0x6faf70`). The tax
rate (order 4) and the gift box (order 101) count the same way. The top bar's
production points (`0x450220`) are not drawn again, so the port's are left.

**Cause**, proven by three tests that failed first: the figures read the
planet's stored shares; the words rounded the share, not the AU; the drag gave
whole per cents; the arrows stepped 5%.

**Share.** 512 thousandths gives exactly the original's figures; 511 and 513 do
not. A thumb dragged 35 pixels from 5142 AU lands on 58473 of 114281 AU, 51%,
which is that share.

| Figure | Before | Original after | Port after, share 512 |
|---|---|---|---|
| Military | 4% | 51% | 51% |
| Production | 2681 | 26959 | 26959 |
| Pollution | 3034 | 32125 | 32125 |
| Expenses | 6870 | 60.2k | 60.2k |
| Ending bank | 108.4k | 55.0k | 55.0k |
| Production Points | 1583 | 4421 | 4421 |

The slider put back gives the first figures and leaves no order.

**119c** had its own cause: share 45 buys 5142 AU, which is 4.4995%, so 4%.

**Turn.** Played with share 512, the stored share is still 512 on turn 201, the
bank opens at 55.5k (original 55.5k, port before 54.6k) and Production Points
are 3778 (original 3777, port before 3781). The one point is not explained.

**Differences left**

* Done since ([`kept-orders.md`](kept-orders.md)): categories lowered because
  another took more than was left are no longer ordered as the person's own.
* A new tax rate changes the income shown at once. The original shows it once
  the screen is closed and opened again.
* The held bar and arrows (repeat after 0.5 s and 1 s, then every 0.1 s) follow
  the trace; they were not tried in a running window.
