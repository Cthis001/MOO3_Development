# Plan: letters marked in text boxes (row 7.14, 2026-12-26)

1. Read in the original what the mouse and the keys do with marked letters
   (`0x72f0a0`, `0x72f260`, `0x72f430`, `0x730460`, `0x730570`, `0x72fcf0`): written down
   in `ui-layouts.md`, "Text boxes: focus and cursor".
2. `TextField` keeps the two ends of the mark, with the rules and their tests.
3. `screen` draws the green ground and notes where a box with the focus lies; the
   window's press, move and release go to that box, whichever screen it is on.
4. Ctrl+S opens SAVE GAME with the whole name marked, so that typing replaces it.
5. Watch it in a running window, then the plan's row, and merge on green Windows and
   Linux.
