# A player who drops is reported as gone once (row 4.19)

Found by the rebuild of a40e1b7e, 2026-12-28: `net::tests::a_player_who_drops_can_rejoin` failed once with other
work beside it. The host heard "left" twice, then "back".

## Cause

Two places report a player as gone, and the second does not know of the first:

* `gather_commits` (moo3-net `turn.rs`), when the loss is noticed while the host waits for the others' turns;
* `tell_seats` (client `net.rs`), after each turn and between turns: everybody in `known` without a seat.

`known` was not told what the turn had reported. So the host's window and every guest heard it again after the turn.
It does not take a slow PC: whoever leaves while the host waits for the turn is reported twice. In the test the
player leaves before the host ends its turn, and only a loaded PC notices that late.

A guest that takes the game over has the same fault: it heard from the old host who had left, but starts `known`
from the game's state, where they still count as people until the next turn.

Both are older than PRs 728 and 729 (PR 604).

## Change

The turn thread keeps `away`, whom its window has been told are gone, from the turn's news and from the host's word
between turns. `tell_seats` leaves them out of `known` before it compares. No message and no turn rule changes.

## Tests

* `who_leaves_in_a_turn_is_told_at_once`: also only once, for host and guest, over two more turns.
* `a_new_host_does_not_say_again_who_had_left`: a guest hears of one player, then the host goes, between turns and
  in a turn.
* The test that failed stays as it was.
