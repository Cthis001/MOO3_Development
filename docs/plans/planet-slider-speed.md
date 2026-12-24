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
     can one pass make several steps? What sets the bar's pace (+47 in 1.5 s
     is six repeats of 5 pixels, not ten)?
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
