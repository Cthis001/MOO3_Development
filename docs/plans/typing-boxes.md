# Plan: keys in the boxes the player types in (row 7.14)

Found by QA (item 330) on the KLACKON turn 200 save. Screens only: no turn rule,
save or protocol changes.

1. **Escape in a planet's RENAME** closes the planet screen. PR 687 did this
   already; checked on main.
2. **A new name on the Planets list the same turn.** The original runs an order on
   the player's own game at once (`0x6faf70`). RENAME's two orders, for a planet and
   a star, join `Command::shows_at_once`, so every screen has the new name.
3. **SAVE GAME takes typing as it opens**, after the name's end. The original means to
   mark the whole name but marks nothing (`0x72f850`, original bug 200). Ctrl+S had
   the name marked in the port, so typing replaced it; that goes. SAVE DEV PLAN is
   the same panel code.
4. **Escape in the encyclopedia's search** closes the encyclopedia. In the original's
   code no text box sees Escape (`0x4d0020`), so one place in `main.rs` now sends it
   past all of them: also a star's RENAME, the names on the ASSEMBLY screens and
   the ENGINES panel's speed box.
5. Kept, as they match: a design's name with Escape, Enter in the search, a click
   elsewhere while typing.
6. Tests, a run in a window, the whole suite with the install; PR; merge on green
   Windows and Linux.

## Outcome

Done as planned.
