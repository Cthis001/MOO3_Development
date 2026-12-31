# Handoff: what waits in an original save's diplomatic messages (rows 7.5, 8.4), 2026-12-30

## What this thread did

QA saw a planet given away in an original save stay with its owner in the port. [Plan and what was found](../../plans/pending-diplomacy-in-original-saves.md).

* The port read an original save's waiting messages without their contents. Now it reads what a gift, a demand and an exchange give and ask for, and
  what a counter-offer to any proposal wants besides: planets, technologies, promises and promises about a third empire. Everything else in
  those messages (treaties, trades, peace offers, declarations, answers) was read before.
* **No declaration of war was waiting in QA's save.** The original forgets every order of the turn being played when it saves (original bug 217). QA's
  save of turn 201, played on in the original on this PC, brings no war with the Kinokovi; the battle at Tegmine comes from the gift alone.
* Protocol 130, `PastRules::loads_without_items`: games begun from an original save on an older build start as they did there.

## Checked

* QA's save: Tegmine III is the Kinokovi's after the turn and a battle between the two is fought there, as in the original; without the change it stays.
* 65 pairs of the original's own saves: given technologies 12 of 12 and given planets 3 of 3 change hands, before none. In exchanges and
  counter-offers 48 technologies moved in the original and 40 here (before 2), 8 planets and 9 (before 0). Whether an offer is taken is dice.
* Tests of the kept saves of every earlier build, parity (5 of 5), the client's `planet_screen` tests (56), Clippy.
* The port's own older saves on this PC, the longest of each game (165): the first 33, all begun from an original save, load and none is refused. The rest
  were still loading when this was written; the list with each result is `MOO3_RE/pend130/loaded.txt`.
* The macOS check of the first push failed because GitHub had no Mac free, not because of a test.

## Left

* Nothing else that is pending in an original save was found lost: other orders of the turn being played (fleets, taxes, designs, spies) are not in
  its saves either, so there is nothing to carry over.
* What [the thread before](../host-says-goodbye/handoff.md) lists under "Left" stands. The ordered list of what comes next is section 5 of
  [the plan](../../project-plan.md).

## Traps

* A save named after an order given in that turn does not hold the order. Look in the file before calling it lost by the port.
* `MOO3_RE/pend130`: `one.sh SAVE NEXT TAG` plays a turn of a save in a copy of the original (about 40 s), ceding all battles and closing the Master's Notes;
  `zz_pend.rs` (in `crates/moo3-data/examples`) prints every waiting message. `crates/moo3-sim/tests/pending_diplomacy.rs` counts what changes hands
  over pairs of saves.
