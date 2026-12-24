# Plan of execution: small screen gaps from QA (2026-12-24)

Goal: clear the small differences QA logged on builds up to 16b6d14 (KLACKON,
turn 200). The original's bugs are kept and listed in `docs/original-bugs.md`.
Evidence: QA's pictures of both games, side by side, and the exe.

1. **One scroll bar for lists that move by pixels.** The Senate's `bar.rs`
   already moves as the original's bars do (`0x706c10`, `0x706950`): five pixels
   of thumb for an arrow or a notch, rows cut at the box's edges. Make it the
   client's (`scroll_bar.rs`) and use it for the lists below.
2. **SAVE GAME, LOAD GAME.** Plain names (no `AutoSaveHistory`), the player's
   own saves A to Z and the autosaves last, the race of the original's saves,
   nothing picked at first, DELETE and LOAD greyed until something is, SAVE
   greyed with its name rubbed out, the bar and the wheel of step 1.
3. **Save and load panels, development plans' too**: the whole screen behind
   them darkened; DELETE PLAN greyed with nothing picked.
4. **Planets list, SitRep, Exchange Items**: the bar of step 1. A name of two
   lines in Exchange Items makes its row taller.
5. **Victory OVERVIEW's Rules of Engagement details**: when its bar shows.
6. **RECRUIT THIS SPY TYPE** lit on a full training line until something is
   pressed, as the original's.
7. **Planet screen**: "Attacks: 10" and POPULATION CHANGES lit. Check first:
   QA's own picture of the original (`qaB_58`) shows both.
8. **A new or loaded game shuts the star system screen** and whatever else of the
   last game was open.
9. **Check**: fmt, clippy, all tests; the port's pictures on cthis's PC with the
   real files; `ui-layouts.md`, the project plan's row, this file's result,
   `docs/handoffs/small-screen-gaps/handoff.md`; one PR, merged once Windows
   and Linux pass.

An item that turns out large is left and named in the handoff.
