# Plan: hand-set taxes and spending are kept as the original keeps them (row 9.8)

Two faults found by `early-unrest.md`:

1. Loading a save from the original drops the tax and spending orders the
   person set by hand (`tAICommerce` `+0x1c`), so the viceroy moves them at once.
2. When one spending slider pushes others down, the port keeps those too as the
   person's orders. The original keeps only the one that was moved.

Steps:

1. **Confirm** both in the original's code, and settle when in the turn the
   records are aged against the autosave and the viceroys: a record read one
   turn off holds the viceroy a turn too long or too short.
2. **Load** the records of orders 4 and 6 (`original::empires`). A failing test
   first. A port game begun from such a save must still load: its turns were
   played from a start without them.
3. **Only the moved slider** is the person's. A failing test first. Orders in
   existing saves must play as they did, so the new meaning needs a new order.
4. `PROTOCOL`, a kept save and `PastRules` as `docs/decisions/save-format.md` says.
5. Tests here and the save-gated ones on the PC; then the KLACKON turn 200 to 207
   stretch again, against QA's bank figures (T205 1.5-2.5k against 3.2-5.1k).
6. Notes, plan row, handoff, one pull request.

Known before the fix: KLACKON's turn 200 save and the original's autosaves of
turns 201 to 205 hold no record of order 4 or 6 at all (only order 61), so fault
1 cannot be what lowers the port's tax revenue there.
