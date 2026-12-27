# Plan: unrest words, Escape on Ship Design, box limits (row 7.14)

Found by QA on the KLACKON turn 200 save. Screens only: no turn rule, save or
protocol changes.

1. **Unrest on the planet screen.** The original takes the word from the `UNRST` list
   by the worst region's state (`0x572b30`), as the top bar does: Content, Unrest
   Level 1, 2, 3, Revolt, Subjugated. The port wrote "Unrest" for all three levels.
2. **Escape with an item panel open on Ship Design** (item 333) shuts the panel alone.
   Each panel, not just ENGINES, sets the button Escape presses before the screen's
   (`0x9d9368`). PR 690 had read that pointer as a question's.
3. **The ASSEMBLY names** (item 334) stop at 17 characters: a count from the screen
   files, not a width. The name the game puts in may be longer and is not cut. The
   other boxes checked against the files: an empire's name 20 (was 24), a save's 50
   (was 40), the multiplayer names 31 (was 24), chat lines 255 (was 120 and 80);
   planet, star, design and encyclopedia right. QA's measurements agree. SAVE GAME's
   box refuses the characters no file name can have.
4. **New-spy SitRep lines**: the shipped strings have three and the port draws among
   all three. Nothing to change.
5. Tests, a run in a window, the whole suite with the install; PR; merge on green
   Windows and Linux.

## Outcome

Done as planned.
