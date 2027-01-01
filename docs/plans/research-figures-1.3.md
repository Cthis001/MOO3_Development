# Plan: the research screen's figures are right in 1.3 (row 10.18)

cthis chose it for 1.3 on 2026-12-31 ([original-bugs.md](../original-bugs.md) row 144, "TURNS REMAINING on the Research tab" and the top
bar's forecast). How the original does it: [research.md](../reverse-engineering/research.md), "The turns it is said to need" and "The
RESEARCH tab's sliders". A game of the original's keeps all of that.

## What changes in a game of 1.3

1. **Turns.** TURNS REMAINING, and the SitRep's lines on overruns and sabotage, leave out the project's roll of 1 to 12 less 3. The roll is
   still made and kept with the project.
2. **Forecast.** The additional research is priced over what all the planets buy, as the turn itself does it, not over the last one's.
   The planets' capacity is added up before it is cut to a whole number, as the turn does too.
3. **Shares.** The Technology screen's shares are kept as it showed them, locked ones too.

## Only screens: no protocol number

* The turns are worked out to be shown. A report is not hashed, not sent and not in a stored state.
* The forecast is read by the client alone.
* The shares go as orders every build has and plays alike: each school's with `raw` (only the share is written), then `SplitResearch`,
  which splits the turn's points by them, as the turn's opening did. Without the second the points would follow a turn late.
* So two builds play a 1.3 game alike, and older saves play as before. The kept saves must come out byte for byte.

All three ask `GameState::edition`, never the player's setting.

## Steps

1. Tests in both versions: the turns and the lines told, the forecast against the sum and against a played turn, the shares after
   closing, with locks, while they wait and after the turn.
2. The three changes (`projects.rs`, `spending.rs`, `main_screen.rs`).
3. Kept saves, the tests on the original's own saves, format, Clippy.
4. Plan row, original-bugs.md, research.md, ui-layouts.md, handoff.
