# Handoff: diplomacy messages left unanswered (row 8.4), 2026-12-29

Status lives in [`docs/project-plan.md`](../../project-plan.md).

## What this thread did

[Plan and figures](../../plans/unanswered-messages.md). QA saw a message from the Mochlamg stay in the original's in-box from turn
68 to 69 when nobody answered, and go in the port. No fault: they are two messages, praise on turn 68 and a trade offer on 69, and
whether one comes is dice. **No rule changed**, so no new protocol; the rule has a test of its own now
(`diplomacy::tests::a_proposal_left_alone_is_gone_the_turn_after`).

* **How long one lives**: one turn. An offer nobody answers is deleted as the next turn starts; its sender is not told.
* **Opening it** changes nothing. Watched in the original: opened, not answered, gone the next turn.
* **The sender** may write again at once, waiting only as after any offer it made.
* **It costs nothing** beyond what reading any new message costs.

Network games settle answers in the same turn code, so the same holds there; not watched with two windows.

## For QA

One run from a save is one roll of the dice in either game, however often it is repeated. To tell a message kept from a new one,
open it on both turns and compare its words.

## Left

* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* An original's save holds its dice, so three equal runs are one sample. `MOO3_RE/unans105` has the scripts that play a save on in
  the original with other dice (`batch.sh`) and count messages in both games (`cmp.py`).
* All copies of the original must be started before any of them loads a game, or the others lose their picture.
