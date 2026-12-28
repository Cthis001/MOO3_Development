# Plan: the tab bar's end, LAUNCH and the colour list

Row 7.14 of [`project-plan.md`](../project-plan.md): three small differences QA saw on build d1100ee9.
Client only: no turn rule, order, protocol or save change.

| What | The original | The port |
|---|---|---|
| The tab bar's right end | `vict_btn` of `MainUI_Screen` is 100 wide at 703, so it ends at 803, and its foot at 602; the original's window ends at 800 by 600 and cuts it | Drawn past the frame in every window wider than the frame |
| The form of CREATE GAME | Both buttons are always there. Opened (`0x4ef840`), LAUNCH (`startGam`) is greyed; once CREATE (`launch`) is pressed (`0x4f0420`), CREATE is greyed and LAUNCH is not, and CREATE GAME and RESUME GAME are greyed too | Shows only the one that works, and leaves CREATE GAME and RESUME GAME lit |
| The colour list of CHOOSE RACE | Goes as a button goes down off it (`0x425550`) | Went as the button was let go |

## Steps

1. Cut the main screen's pictures at 800 by 600 before they are scaled to the window.
2. Grey the buttons of the form instead of hiding them; its heading stands where its layout says (14 across,
   20 above the panel).
3. Close the colour list in the press that holds a button down; what is under it still acts when let go.
4. A test for each, pictures before and after, `ui-layouts.md`, the plan row, the handoff.
