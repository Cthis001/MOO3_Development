# Handoff: the LAN list shows a saved game's real number of players (row 4.12), 2027-01-01

## What this thread did

[Plan and cause](../../plans/lan-list-player-count.md). The search's messages, the turn rules and `PROTOCOL` are as they were.

* A saved game hosted again was listed with 0 seats until its save had been read, which takes longer the longer the game:
  QA saw "GAME5584 (1 of 0)" for a save of turn 202.
* `net::host_lobby` now takes where to answer LAN searches (`listed_at`) and opens the listing itself, once it knows the
  seats. So a saved game comes onto the list a little later than before, when players can come in, and with "1 of 2" at once.
  One that cannot be read is never listed.
* If UDP 25711 is taken, the host still reads so, now after "Reading the saved game ...".
* Tested with saves of one, two and three people and a new game
  (`a_hosted_game_is_listed_with_its_seats_from_the_first`). The tests of a running game, a player who comes back and a new
  host pass unchanged but for the new argument.

## Left

* Not looked at on screen between two PCs: host a long two-player save and watch the other PC's list. It should show nothing,
  then "(1 of 2)", and "(2 of 2)" once the other has joined. A new game shows "(1 joined)".
* What [the thread on a host who has ended its turn](../rejoin-host-ended/handoff.md) lists under "Left" stands.
