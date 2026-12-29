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

## Outcome (2026-12-29)

| Rule | Original | Port before | Port now |
|---|---|---|---|
| Health bars in a network game | none for anyone on Watch, with a side in the battle or not | shown | none on Watch |
| SPACE | presses what is under the pointer; there is no pause | paused that player's picture only | in a network game presses the panel's button; alone it still pauses |
| "WAITING ON OTHER COMBATS" | on a battle that shares a task force with an earlier one, for everyone in it, alone too | never | the same |
| Two allies against one enemy at a star | one battle | two, one after the other | one (protocol 97) |

The rules were read in the original's code; none was watched in a running network game of it. Seen in two client windows of
the port, with a battle of three empires staged by a scratch build: the waiting row in both, its choices dead, and free
once the first battle was over; bars for the player in control and none for the one on Watch; SPACE on the field changing
nothing and on GENERAL RETREAT calling the retreat; two allied players in one row against a third empire.

Left as it was: within a group of battles that share task forces the original draws their order from a table; the port
keeps the order of the empires.
