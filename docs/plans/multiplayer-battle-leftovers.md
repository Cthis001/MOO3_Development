# Plan: what was left of battles in a network game (rows 8.1, 8.2)

Three things were open: a watching player's health bars, "WAITING ON OTHER COMBATS", and what SPACE does. Each rule is read in
the original's code first; the port changes only where it differs.

## Steps

1. Read the rules (bars `0x4d85b0`; keys `0x41b2b5` and `0x4d9070`; waiting `0x474fe0`, `0x472820`, `0x4748d0`, `0x481750`).
2. Bars: in a network game nobody on Watch sees them on the field.
3. SPACE: in a network game it presses the panel's button under the pointer. Alone, the port's own pause stays.
4. Waiting: a battle that shares a task force with an earlier one waits for it, in one-player and network games.
5. Merging (`0x473010`), found on the way: battles at a star whose sides are allies of each other are one battle. A turn rule,
   so protocol 97, with a kept save.
6. Tests for each, two client windows, `driver.sh parity`, the plan rows, the handoff, one pull request.
