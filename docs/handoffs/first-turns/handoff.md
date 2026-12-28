# Handoff: a new game's first turns (row 7.14), 2026-12-28

Status lives in [`docs/project-plan.md`](../../project-plan.md).

## What this thread did

[Plan and numbers](../../plans/first-turns.md). No turn rule changed: the network protocol stays as it is.

* QA's four differences between one new game of each kind were one fault and three that are not.
* The fault: MY FORCES kept saying "Destination: None" after CREATE COLONY. It now names the planet a force is sent
  to settle, or the end of its route, as soon as the order is given (`system_screen::force_details`, `0x589460`).
* A turn 1 treasury in the thousands comes from an abandoned colony in the home system. A fresh game of the original
  now shows one, with the same money a turn later as the port.
* An empty UPCOMING POSSIBILITIES on turn 1 is as common in the original (6 of 72 empires, 5 of 108 in the port).
* A colony on turn 2 or turn 8 is the planet's climate, by the same rule in both games.

## Left

* QA is gathering six new starts of each game and colony orders with their landing turns (`first_turns` on the share).
  They can be set against the table in the plan; nothing in them is needed for this row.

## Traps

* A planet's bank is not the empire's treasury: the planet screen and the top bar never agree.
* One game of each is not enough to call a new game's figures a fault: `MOO3_RE/young_money` has the first five turns
  of eight games of the original, and `MOO3_RE/first_turns` the probes that read them.
