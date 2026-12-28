# Handoff: a player who drops is reported as gone once (row 4.19), 2026-12-28

Status lives in [`docs/project-plan.md`](../../project-plan.md).

## What this thread did

[Plan and cause](../../plans/left-told-once.md). `net::tests::a_player_who_drops_can_rejoin` had failed once on a
loaded PC: the host heard "left" twice. The turn reported the loss, and `tell_seats` reported it again after the turn,
to the guests as well. A guest who became the host did the same. The turn thread now remembers whom its window has
been told are gone (`away` in `net.rs`). The message and turn rules are as before.

Players saw little of it: the window writes the line "has left" once until that player is back (`left_said`).

## Left

* A guest that takes over still waits for a player the old host had lost, as it did before (`Successor::take_over`
  looks only at the game's state for who plays). That costs time, not the game.
