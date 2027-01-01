# Handoff: a new network game takes 16 people (row 4.22), 2027-01-01

## What this thread did

[Plan, the original's code and the cause](../../plans/network-player-limit.md). `PROTOCOL`, the messages and the turn rules are as they
were.

* **The original's limit is 16 people, the host among them** (`0x4a88d0`, `cmp ebx, 0x10` at `0x4a898f`), not the 8 of its readme. Computer
  empires have slots of their own and take nobody's seat.
* **The port's lobby had 31 seats**, the room for all empires, and refused a person only when none was open. It now counts the people apart
  (`moo3_net::lobby::MAX_PEOPLE`): the 17th hears "The game is full.", as in a resumed game, and the host's chat says "Zed could not join: the
  game is full." A seat is free again once somebody leaves.
* The LAN list shows "(1 of 16)" and "(16 of 16)" for a new game, where it said "(1 joined)".

## Worth knowing

* 16 people and the most computer empires (16) make 32, one more than the 31 a game has room for beside the New Orions. The port then
  starts with 15 computer empires and says nothing. The original gives slot 16 to the 16th person and then to a computer (read, not played).
* The waiting screen names 8 people at most: the original's `Waiting.dat` has ten lines, one for the title and one for the computer
  empires. With more people the others are left out there (not changed); the turn waits for them all the same.
* `--host PORT --players N` on the command line still takes 2 to 8.

## Left, as leads

* Not played: 16 windows or computers. The tests play one turn with 16 people over local connections.
* Who comes into a new game's lobby after LAUNCH, while the others choose their races, is let in as before, and seems not to be asked for a race, which
  would hold up the start (read in `host_lobby`, not tried).
