# Handoff: chance after a reload as the original's (row 9.91), 2026-12-24

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoff before is
`git show 8fd795e:handoff.md`; what it and the older ones it names list
as next still stands.

## What this thread did

Plan and numbers: [`docs/plans/chance-after-reload.md`](docs/plans/chance-after-reload.md).

* The original: the same save and orders give the same turn; other orders shift
  most later dice, everybody's. Traced from the exe and 88 saves, not replayed.
* The port: those steps draw one after another on one stream a turn. A step
  takes it with `GameState::take_dice` and must give it back with `keep_dice`.
  A step run inside another gets a branch, not the same numbers. Computer
  players, battles, growth and migration keep streams of their own (`rng`).
* War declarations are as frequent as the original's; nothing changed there.
  The wars after turn 200 come from the player's own declaration in that save.
* Port saves made before this stop at their first turn ("another build or other
  rules"). Comparisons against state hashes from before it do not hold.

## For the next QA

* Reload a save twice with the same orders: the same turn. With other orders:
  other events, trade changes and spy results within a few turns.
* From the KLACKON turn 200 save Kinokovi and Talauius are at war on turn 201 in
  every port game, from a call waiting in the save. Does the original show it?

## What is next

* **The last kind of message sent is never forgotten** (`last_sent`): the
  original clears it at step 4 of every turn (`0x5b4b06`). In the port one offer
  keeps the wait for the next of its group at 0 and the same kind is never sent
  twice running, which probably means too few offers from computer empires (QA's
  lead from row 8.4). A small rule fix; count the messages before and after.
* A failed war roll's relation penalty (`FailMods`) is not ported.
* The port's steps run in its own order (expeditions first, for example), and
  the planets' scrapping shares one stream where the original has one a planet.
