# Plan: ground battle reports tell the truth in 1.3 (row 10.23)

cthis chose it for 1.3 ([original-bugs.md](../original-bugs.md) rows 73, 74, 75, 134, 190, 191 and 192) on 2026-12-31, and the two
texts at the end of that file on 2027-01-01. How the original does it: [ground-combat.md](../reverse-engineering/ground-combat.md),
"The radio report". A game of the original's keeps all of that.

## What changes in a game of 1.3

"Lost" below: the listener lost ground or the planet, was thrown off, or attacked and moved nothing. A defender who held has not lost.

| What | 1.3 |
|---|---|
| Listener's plan | A losing line for who lost, a winning one otherwise. The row is found by the plan's name, for both sides; a plan without one (Massed Force, Surrender) gives no line |
| Opponent's plan | The other column. The sheet has only blanks there |
| Outnumbered | By the strengths the sides came with. 3 times or more: grossly. 2 times or more: outnumbered. One side and one level at most |
| Cannot hit, cannot damage | Said of the side that fired: more than 95% of its shots missed, or of those that hit were stopped. The original weighs them by the wrong side's shots and says them of the wrong side |
| Hostile environment, battleground | As in the original, which has them on the right side |
| Troops | The listener's most numerous type of unit with a line (then the stronger, then the earlier), once; and the listener's species, whose lines are blank in the sheet and so are passed over |
| Win, lose or draw | Lose for a negative result. Blank in the sheet |
| How it ended | Ground lost has its own lines |
| Battleoids | Their words, which the strings file under `RSUBAT` where the sheet says `RSUBAR` |
| Account | "Special weapons: " always there; the region counted from 1 |
| Panel | CEDE ALL, or time running out, in the ground phase: "Resolving Remaining Ground Combats" |
| Combat Scheduler | "Began" is counted as the battle starts, by the missions and the planet it is fought at, as "left" is after it. So "6 / 5" cannot show |

## Only words: no protocol number

* The report draws from a copy of the battle's stream. A captured technology is drawn after the **original's** report in both versions
  (`GameState::capture_technologies`), so no outcome moves.
* The scheduler's second count is in the turn's report alone: not hashed, not sent, not in a stored state.

## Steps

1. Tests in both versions, then the code: `radio::report_v13`, `ground_window.rs`, `main.rs`, `scheduler.rs`, the count in `battle.rs`.
2. A test over the real sheets: many made battles, no `ErrorVal`, no empty tag, no line that goes against the result.
3. Format, Clippy, the touched tests.
4. Plan row, original-bugs.md, ground-combat.md, combat-and-columns.md, handoff.
