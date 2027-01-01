# Plan: the encyclopedia's search results in the original's order (row 9.30)

**Goal.** A KEYWORD SEARCH lists its topics in the order the original does. Nothing
else changes: the same topics are found as before.

**Cause, read in the original's program.** The search (`0x4b7890`) has no ranking and
no sort. It walks the table of all display strings from its start (`0x498860`) and on
from the last hit (`0x498b10`), and adds a row for each `EGK_` string that fits. That
table is a tree (`0x6e8970`) in the order of its keys' ids, and an id (`0x6f0960`) is
the key's first 8 letters packed with the **last letter as the highest byte**. So the
results stand by topic key read from its end: `INSB`, `KLAC`, `TACH`, `INSO`. The port
lists them by key read from its start.

**Steps.**

1. Failing tests: one with invented strings, one on a real install with QA's lists.
2. `Book::from_strings` puts its topics in the order of the ids; `find` walks them.
3. Describe the order in `ui-layouts.md`, "Galactic Encyclopedia", and add a line to
   the plan's row 9.30.
4. Filtered tests, fmt and clippy of `moo3-client`; PR; merge when Windows and Linux
   pass.

No rule of the game changes, so there is no new protocol number.
