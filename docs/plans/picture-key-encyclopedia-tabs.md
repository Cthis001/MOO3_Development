# Plan: Shift+F4, and the bars' buttons over the encyclopedia (9.22)

Left over from the [hot keys](hot-keys.md).

1. Read both in the original's code: `0x777a10` and its callers, `0x44e180` and
   the tabs' `0x44fd00`. Results in
   [`ui-layouts.md`](../reverse-engineering/ui-layouts.md), "The main game's hot keys".
2. Encyclopedia: a failing test, then clicks above and below it go to the bars, as
   over the ASSEMBLY screens. GAME MENU's list is asked first, for it lies on top.
3. Shift+F4: the next frame is drawn again on a texture and written as a PNG file
   with the original's name, by the code `--screenshot` uses.
4. Press both in the running client; fmt, clippy, tests; notes, plan row, handoff.

Client only: no turn rule, order, protocol or save changes.
