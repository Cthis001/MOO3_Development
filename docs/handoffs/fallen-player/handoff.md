# Handoff: a fallen player holds nobody up in a network game (rows 4.6, 4.7), 2026-12-30

## What this thread did

[Plan](../../plans/fallen-player.md). No message and no turn rule changed, so the protocol stays at 134 and old saves are untouched; 136, kept for this thread, is free again as far
as this thread goes. `replay_started` in `moo3-net/src/save.rs` was left alone, as another thread works there.

* **One rule says who is out for good** (`moo3_net::turn::fallen`): the empire is dead, or a breakaway empire has its slot since. The second matters: a
  fallen player who came back late would have got the rebels' empire.
* **No way back in.** The game list no longer counts a fallen empire, and its player is told that it has fallen. This holds for a fallen guest and a fallen
  host, and with a new host too, as all use the same door.
* **No turn waits.** A fallen player's machine leaves by itself as the turn is over, also with the end screen or a movie up, and the host lets go of such a seat anyway.
  When a host falls, the next living player hosts at once; before, the others could wait 15 seconds for another who fell on the same turn.
* **A resumed save** has seats for the living alone. If one is left, they can press LAUNCH alone. The save is played again before players come in ("Reading
  the saved game ..."), which takes about a turn's time, so a save that cannot go on now says so there and not after LAUNCH.

## Checked

* Tests for a fallen guest, a fallen host, a host and the next in line falling together, coming back under one's own and another name, and a resumed save.
* Every test program of the workspace, and all network tests of the client four times over on four busy processors; results are in the pull request.
* Two windows on one PC with QA's save (`qaB_r97_siege_5df7509f`, turn 96). The guest fell on turn 110; with its end screen still up the host played on to 115.
  The list said "1 of 1, in play", and the guest was told "The empire Name7960 has fallen: the others play on without it". The same with the empires swapped, so
  that the host fell: the guest hosted at once and played on. The host's autosave of turn 111 went on with one player.

## Left

* Between two PCs it was not tried; nothing in it depends on that.
* A fallen player who loads their own last save alone still gets the map of the dead empire. It holds nobody up; the original has no such save to compare.
* What [the thread before](../computer-product/handoff.md) and those before it list under "Left" stands.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* A name decides who comes back. Once somebody has fallen, a player who dropped must type their empire's name, as the message tells them; the only free empire is not given to just anyone.
* `Command::Resign` makes an empire fall on any turn, which is how the tests do it without a war.
* `MOO3_RE/fallen` has `fp.py`, which drives two client windows with QA's save (steps on stdin).
