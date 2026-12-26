# Texts break where the original's do, in any window

QA compared the Finance screen on the KLACKON turn 200 save: SELECTED OPTION
INFORMATION broke a word later than the original's, and the PLANETS tab was red in the
original only.

1. Find the rule for the line breaks (`0x72c0f0`, `0x72be70`, `0x75d610`) and what
   lights the tab.
2. Measure a line as the original does on its own 800 by 600 screen
   (`image::measured`, `Painter::measure`), not on the window's.
3. A test with QA's three lines at four window sizes; pictures of the budget, the tax
   and other wrapped texts beside the original's.
4. The tab: QA found it red only under the pointer, where the port lit no tab. Light
   tabs as buttons are.
5. The notes, the plan's row, `handoff.md`, a pull request.
