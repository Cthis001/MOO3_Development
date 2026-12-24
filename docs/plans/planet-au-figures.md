# Plan: the Planets list's AU, unrest and queue lines, and gifts from planets (row 9.65)

Goal: the INFORMATION list shows the original's AU, Unrest and second queue
line for the KLACKON game's turn 200, and the gifts planets send to the
empire match the original's as far as a traced cause allows. The ledger's
boxes, thousands separators, AU units and the top bar's short numbers are
out of scope.

1. Dump the money figures of the four Achird planets from the save.
2. Trace the three lines and the gift in the exe (`0x4c9e70`, `0x4c9a70`,
   `0x4ca950`, `0x6993b0`).
3. Replay turns 196 to 200, each from its save with no orders, and set each
   planet's gift, switch, balance and income against the next save, the
   person's empire and the computers' apart (`planet_money` in
   `crates/moo3-sim/tests/autosave_compare.rs`, ignored by default).
4. Fix only traced causes: who collects a system's tax, and last turn's
   ledger, both read from the save.
5. Failing tests, then the three lines in `planet_line`.
6. Screenshots before and after; fmt, clippy, tests, the save-gated tests
   against main's, one soak.
7. Write-ups, the plan row, `handoff.md`.

## Result

KLACKON's 43 planets, port against save (the port plays one turn from each
save; computers' gifts were right on all but one planet, before and after):

| Turn | Gifts before | Gifts after | Save | Income off, before | Income off, after |
|---|---|---|---|---|---|
| 196 to 197 | 138,253 | 38,818 | 23,614 | 26,169 | 4,363 |
| 197 to 198 | 118,384 | 24,810 | 20,148 | 32,853 | 8,655 |
| 198 to 199 | 130,227 | 31,464 | 20,523 | 31,073 | 7,051 |
| 199 to 200 | 147,849 | 42,414 | 22,896 | 33,167 | 9,309 |

"Income off" adds up each planet's miss. No planet's income is exact yet.
