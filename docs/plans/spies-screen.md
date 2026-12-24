# The Spies screen as the original's

Source: QA copy B, round 4 (2026-12-24, section 17), port 345925b against the original on
the same saves. Branch built on PR 508, which already brought the line's limit of four,
the summed training time, what is left to pay, RESUME TRAINING and the greyed buttons.

## What is still wrong, and why

1. **Figures.** Every spy of the turn 100 save is short by the same amount: cloak 2, dagger 1
   (held at 10), luck 15, loyalty 0. The save loads right; the screen shows the bare figures
   without the owner's `SpCloak`, `SpDagger`, `SpLuck` and `SpLoyal`.
2. **Names.** Each name is one row of `OperativeNames` too far (Thunder for Thug, Siphon for
   Sion, Dismal for Disembodied, Sasquatch for Sardon). Traced: a comment on the sheet's
   `RowHeadingsStart` line counts as row 0. The original shows the sheet's own column, not the
   strings file, which has other words for 18 rows.
3. **AGENT INSERTION** leaves out the New Orions. Traced: the original lists every empire met.
4. **A new recruit's price** with a `SpyCost` modifier (turn 200: 90 for 120). Traced: the row
   shows the price before the modifier; the treasury pays the price with it.

## Steps

1. Trace 2, 3 and 4 in the exe on cthis's PC (read only).
2. A failing test for each, then the fix.
3. Check on the turn 100 and 200 saves: names and figures equal to QA's list.
4. All tests, notes (`spies.md`, `ui-layouts.md`), plan row, `handoff.md`, PR, merge once
   Windows and Linux pass and PR 508 is in.
