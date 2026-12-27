# Plan: Up, Down, Page Up and Page Down in lists (row 7.14)

Entry 2 of the handoff of 2026-12-26, one PR. In the original the keys go to the list under
the pointer (`0x706c10`, `0x7075a0`, `0x705590`); write-up in
[`ui-layouts.md`](../reverse-engineering/ui-layouts.md).

1. The lists the wheel turns take the keys: Up and Down as an arrow of the bar, a page as its track.
2. Planets and the shipyards' FLEETS lists, once a line is picked: Up and Down pick the next.
3. Test of the three lists; the SitRep and Planets tried in a window.

Left: End Game's and the Combat Scheduler's Up and Down only scroll, though their lists have a
picked line in the original. In SAVE GAME the keys go to the name box alone.
