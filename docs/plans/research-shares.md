# Plan: research shares stay at 100 percent (row 7.14)

**Goal:** the school sliders on the Technology screen's RESEARCH tab always add
up to 100, moving as the original's do.

**Found by QA** (copy B, build 04dbc9c, section 68): an arrow adds 5 to one
school and takes nothing from the others; the shares reached 140. The original
went from Economics 17, Mathematics 14 to 20 and 11.

**Cause.** The sim already rebalances an order (`research::set_slider`). The
client showed only the clicked school's queued order, so the screen and the
game disagreed. Its step (5) and one order a click were guesses.

**The original's rule** (read from `moo3.exe`; details in
[`research.md`](../reverse-engineering/research.md), "The RESEARCH tab's sliders")

* A press moves 1 point. Held, it goes on after 1 second, a point a frame.
* The others give or take one point each a round, in the list's order (EB, MC,
  EN, BS, PS, SS), always from the first, skipping locked ones, the one moved
  and, when taking, those at 0. So single presses empty the first one first.
* The screen moves its own copy and shows all six lines at once. Closing it
  sends all six as order 57, each of which rebalances the others again.

## Tasks

1. **Sim:** `set_slider` walks the schools in the list's order, not the sim's
   (which puts BS before EB). Only a person's orders use it; the computer's are
   raw, so games without a person's order do not change. Test: QA's figures.
2. **Client:** a copy of the shares while the screen is open, 1 point a press,
   held arrows, six orders on closing or ending the turn. Tests: the total is
   100 after every press; the orders; what reopening shows.
3. **Check:** fmt, clippy, all tests; the KLACKON turn 200 save on the PC.
4. **Record:** research.md, ui-layouts.md, original-bugs.md (the second
   rebalance on closing), plan row, `handoff.md`. Pull request, merge on Windows
   and Linux green.

**Out of scope:** the lock button (needs an order of its own, which changes the
network protocol), dragging the thumb and clicking the track.
