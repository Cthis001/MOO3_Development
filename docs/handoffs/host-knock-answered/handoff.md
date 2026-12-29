# Handoff: a woken host always learns whether the others play on (row 4.17), 2026-12-28

Status lives in [`docs/project-plan.md`](../../project-plan.md).

## What this thread did

[Plan and causes](../../plans/host-knock-answered.md). No message and no turn rule changed, so the protocol number stays:
82 is still free.

`a_room_counts_as_taken_when_its_host_answers` failed 2 times in 61 on a busy PC. The game could go wrong the same way, and
in one worse, so the game is fixed and not only the test:

* **Through a relay a host answered at its room only between turns.** A host waiting for another player's orders was
  taken for nobody, every time. Its door now has a thread of its own (`Doorman` in `net.rs`) that answers at any time.
* **The answer had 3 seconds.** On a loaded PC it took up to 1.9 against 0.1 alone; one held back for 4 seconds was never
  heard. A knock at a room now waits as long as the woken host looks.
* **By address** a host in a turn was always found, as the system takes the connection. What could go wrong was a network slow to
  come back after the sleep: the 15 seconds now count from when there is one, a minute at most. All machines are
  knocked at at once.
* A host whose friends are really gone looks for 15 seconds as before, and up to a minute only without a network.

The five tests of a sleeping host ran 200 times on a loaded PC (25 at once beside 60 busy programs) without a failure. The counts for
all client network tests are in the pull request of this row.

## Left

* **Over the internet by address, a player behind a home router** who has not opened the game's port cannot be reached by the
  woken host, which then thinks nobody plays on. Nobody can join that player's game either. Seen from the code, not tried.
* A woken *guest* asks only once whether the host is still there (`Successor::host_is_there`): with its network not yet back it
  can host a second game unawares.
* A real sleep of the host between two PCs is still to be tried. What [the sleeping host](../../handoffs/host-slept/handoff.md)
  lists under "Left" still stands.

## Traps

* `moo3-net`'s `saves` tests take over ten minutes in a debug build. They do not hang.
