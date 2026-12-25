# Plan: dead Planets, research and colony ship controls (row 7.14)

**Goal:** items 6 to 9 of the controls audit (PR 568, `controls-audit.md`) do what they do in the original.

| | Original | Port before |
|---|---|---|
| Planets tab's arrows on Economic, Classification and Military | Open that panel of the planet's screen (`0x4ca4e0`) | Only picked the line |
| Research lock | Switches the school's lock at once (`0x458560`) | Nothing |
| Research thumb and track | Drag; a press beside the thumb steps it (`0x458320`, `0x705ed0`) | Nothing |
| CANCEL COLONY, CANCEL OUTPOST on a task force | Order 73 with mission -1 (`0x58a7f0`, `0x49be50`) | Grey |

## Tasks

1. **Trace** what the notes do not say in `moo3.exe`.
2. **Sim:** order `SetSchoolLock`, order `CallBackSettlers`. No rule of the turn
   changes, but the orders are new, so `PROTOCOL` goes up and a save is kept.
3. **Client:** locks and shares read with the waiting orders in their turn
   (`main_screen::ordered_research`), so a lock shows and counts at once; the
   slider as a small state of its own (`school_slider.rs`); the arrows as one
   table (`PLANET_JUMPS`); `settles_at` for where a force is sent after this
   turn's orders, wherever a screen asked for that by itself.
4. **Check:** tests, then each control in the running window on the PC, on the
   KLACKON turn 200 save and a turn 1 save with a colony task force.
5. **Record:** `research.md`, `ui-layouts.md`, plan row, `handoff.md`; pull
   request, merge on Windows and Linux green.

## Result (2026-12-25)

All four work in the game's window (KLACKON turn 200, HUMAN turn 1). The first
try there showed presses landing 16 pixels left of the drawn thumb, which the
unit tests could not see; a test on the install's layout now does. After the
correction a drag from 25% to 54%, past both ends, and off the line, a held
track and a held arrow all behaved as traced. The order 57 note was read again:
its flag is 0 for all six schools, so original-bugs row 144 stands.
