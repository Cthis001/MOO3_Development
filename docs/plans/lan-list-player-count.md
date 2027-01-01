# Plan: the LAN list shows a saved game's real number of players (row 4.12)

QA on two PCs (build df588ca1): a two-player save of turn 202, hosted again, stood in the other PC's list of LAN games
as "GAME5584 (1 of 0)". "1 of 2" is right: one person in, two seats.

## Cause

* The setup screen put the game on the list (`Listing::open`) with 0 seats before the lobby began. The lobby's own thread
  reads the save first, which plays a turn or more again, and only then tells the list how many seats there are
  (`Listing::update`). Until then every search was answered "1 of 0". The longer the game, the longer that lasted.
* Nobody can come in while the save is read, so the game was listed too early as well. A save that could not be read was
  listed until the lobby gave up.
* A new game had the same 0 for an instant. A running game's `Door` and a new host give their own numbers: they are right.

## Steps

1. A failing test: saves of one, two and three people, held up while they are read: not listed until then, and the first
   answer after it has the right numbers. A new game's first answer too.
2. `host_lobby` takes where to answer searches, not a listing that is already open, and opens it once it knows the seats.
   What went wrong with the port is a line from the lobby, in the words as before.
3. The tests of a running game, a player who comes back and a new host stay as they are and pass.
4. Handoff, pull request, merge once Windows and Linux pass.

The search's messages, the turn rules and `PROTOCOL` stay as they are.
