# Plan: words longer than their box, and SAVE GAME's question (row 7.14)

Follows [the first change](unrest-words-and-box-limits.md). From QA's comparison of
2026-12-27, the original's code, and a copy of the original watched the same day. Screens
only: no turn rule, save or protocol changes.

1. **Long words scroll** (`0x72fcf0`). The original draws the words of a box as far to the
   left as the cursor needs to show, and keeps that place while the cursor moves in what
   shows. The port never moved them, so they ran out to the right and the cursor
   stuck at the edge.
2. **Which boxes cut them.** A flag of the text's rect ("Clipping" in the game's editor,
   `0x6ef940`): set on the planet, star and design names, both ASSEMBLY names, the
   multiplayer names and both chat lines; not on the encyclopedia's search, an empire's
   name, SAVE GAME, SAVE DEV PLAN, the speed box and the turns to run. There the words run
   out on both sides.
3. **The mouse** finds letters where they are drawn.
4. **"Are you sure you want to overwrite this file?"** sits in the middle of its panel, at
   204,226, and CANCEL or Escape on it closes the panel too. The question about
   deleting stays at 243,164 and closes alone.
5. Tests, a run in a window, the whole suite with the install; PR; merge on green Windows
   and Linux.

## Outcome

Done as planned. Two of QA's notes read differently now: a long save name is not cut,
its words left of the box are black on black; and 20 letters "fit" a planet's box
because it cuts them.
