# Plan of execution: slider speed, the AU view and Production Points (row 9.24)

Goal: close the three gaps QA copy B found on build e21aca2 (round of section
139, KLACKON turn 200, Achird I) after the funding sliders of #559.

| | Original | Port |
|---|---|---|
| Right arrow held 0.5, 1, 2, 4 s | +1, +1, +11, +31 | +1, +1, +6, +16 |
| Bar held 1.5 s | +47 | +27 |
| View by AU | `5k AU`, `41k AU`, `0 AU`, `342 AU` | `5148`, `28004`, `0`, `342` |
| AU choice after leaving the planet, or loading | kept | back to % |
| Production Points while a slider moves | stay 1583 until ECONOMICS is folded, then 4021 at 35% | follow at once |

Rules: trace before changing, a failing test before each fix, the original's
quirks kept, no rule of `moo3-sim` changed.

1. **Trace** in the exe.
   * Held arrow and bar (`0x577bf0`, `0x705ed0`, `0x707850`): after a repeat,
     is the next one due from the time it was due or from the time it ran, and
     can one pass make several steps? What ends the bar's +47 in 1.5 s?
     (First supposed to be a slower pace, six repeats and not ten. It is not:
     see the Result.)
   * AU words in `0x577470`: the format and its rounding, and the limit where
     `k` starts. Known shape: `amounts::short` (`0x6eb140`).
   * Where the `FndVwByR` choice is kept: what resets it, whether it is written
     to the settings file, and its value at program start.
   * Callers of `0x5782c0` (Production and Research Points): opening, folding
     ECONOMICS, opening another panel, queue changes, tax changes.
2. **Speed.** Supposed cause, to be proven: `App::hold_funds` sets
   `next = now + step` and makes one step per pass, so a redraw of 200 ms
   halves the pace. Fix: count the steps that are due from the time they were
   due, make them all, then redraw once. The counting is a plain function of
   times, tested with slow passes (table above). A release or a pointer off
   the arrow still stops it.
3. **AU view.** Words as traced; the choice kept outside the screen, which is
   made anew at each opening.
4. **Production Points.** The figures keep what they showed until the moments
   step 1 names. Research Points the same if the trace says so.
5. **Check** on the KLACKON turn 200 save, with a held arrow in a real window.
6. fmt, clippy, tests; `ui-layouts.md`, row 9.24, Result here, `handoff.md`;
   one PR, merged once Windows and Linux pass.

## Result (2026-12-24)

Fixed in the client; no rule of `moo3-sim` changed. The original's rules are in
[`ui-layouts.md`](../reverse-engineering/ui-layouts.md), "The funding sliders".

**Trace**

| Question | Found |
|---|---|
| Held arrow | `0x700a60`: one step a pass, the next due 0.1 s after that pass (first 1 s). It makes up for nothing, but its passes are short |
| Held bar | `0x7061a0`, called by the bar's thumb (`0x707aa0`): the same, first 0.5 s; it stops once the thumb is under the pointer. So +47 was the thumb arriving, not a slower pace |
| AU words | `0x5776a1` calls `0x5641b0` with 1000 and no decimals: from 1000 on `0x6eb140`, below it the whole number, then `BUDGXXAU`. No padding: the lone digit's space is only in `0x6eb140` |
| AU choice | `0x958fd0`, in `.bss`: off at the start, written only by the radio button (`0x577e70`), in no file |
| Production and Research Points | `0x5782c0` writes both. Its one user is `0x578540`, when the small ECONOMICS panel is made: as the screen opens, and as the larger panel closes, also by another panel's opening, but then the new figures find no place and the old ones stay (`0x571f00`; [controls-pass-b.md](controls-pass-b.md), item 2). Not the sliders, the queues or the gift |

**Cause of the pace**: the next step was counted from a slow pass, and each pass
made one. Steps now count from when they were due (`planet_screen::steps_due`).
This is not the original's own sum, but gives its pace on any machine. The
window showed two more losses: the first wait began only after the press had
been drawn, and steps due since the last pass were dropped at the release.

| | Original | Before | After, passes 200 ms apart |
|---|---|---|---|
| Arrow held 0.5, 1, 2, 4 s | +1, +1, +11, +31 | +1, +1, +6, +16 | +1, +1, +11, +31 |
| Bar from 4%, held 0.15, 1, 1.5, 3 s (pointer at 235,353) | 11, 44, 71, 71% | 11, 24, 38, 71% | 11, 44, 71, 71% |
| AU view | `5k AU`, `342 AU`, `0 AU` | `5142`, `342`, `0` | as the original |
| AU choice on the next opening | kept | lost | kept |
| Production Points, larger ECONOMICS open | 1583 | follow | 1583 until folded |

Each fix had a test that failed first, but for the bar's figures, which came
once the pace was fixed.

**In a real window** (release build, 1920 by 1200, clicks posted to it; a pass
took about 130 to 160 ms there), Achird I on turn 200:

| | Expected | As it is | Program stopped half the time |
|---|---|---|---|
| Arrow held 0.5, 1, 2, 4 s | +1, +1, +11, +31 | +1, +2, +12, +31 | +1, +1, +10, +31 |
| Bar held 1, 1.5 s | 44, 71% | 38, 71% | not tried |

With the slider moved, Production Points stayed 1583 and Research Points 234;
folded, Production Points were 4275 at 44%. The AU view read `51k AU`, `0 AU`,
`342 AU`, and was still on for Achird II. That it stays after a load is only
tested (`the_au_view_outlives_the_planet_and_the_game`).

**Difference left**: a press or release is known only when the program comes
round to it, so a hold can end a step off either way.
