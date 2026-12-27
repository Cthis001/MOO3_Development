# Plan: a space battle's mouse, keys and cursors (8.1, 9.28, 9.29)

The battle screen took one task force at a time, dragged the camera with the left
button and had keys of its own. The original picks several, gives orders by a right
click and has a key table for battles.

1. Read the original: the mouse (`0x533380` to `0x535820`), the key table
   (`0x41b2b5`, `0x4d9070`), the held keys (`0x4d8db0`), the camera that follows
   (`0x532700`) and the cursors. Written up in
   [combat-and-columns.md](../reverse-engineering/combat-and-columns.md), "The
   battle's mouse and keys".
2. `battle_controls.rs`: picking, boxes, groups, orders and the camera, with tests and
   no window. `View::selected` becomes a list.
3. The panel lists up to twelve pieces picked; the window passes the mouse and keys on.
4. The cursors in `cursors.rs` that nothing used.
5. Try it in a running window on a staged battle; fmt, clippy, tests.

No turn rule, save or network message changes: an order is the same command as before,
one for each task force.

Not here: SYSTEM VIEW, bombard and invade from the battle, drawing speed, the looks.
