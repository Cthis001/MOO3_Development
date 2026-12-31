# Handoff: network messages in plain words (row 4.15), 2026-12-31

## What this thread did

[Plan](../../plans/network-messages-in-plain-words.md). Words only: no turn rule and no network message changed, so the protocol stays as it is.

* **One place has the sentences**, `moo3_client::net_words`: a function for each occasion (joining by address or room, being turned away, the host lost in
  the lobby or while a race is chosen, a caller the host cannot let in, a port in use, a saved game that cannot be hosted, a game that cannot
  start, a turn that stops the game, a take-over that fails). Each says what happened and, where something helps, what to do.
* **The original's words** are used where it has some: "Network connection lost." for a lost host, "Version Mismatch" for another version.
  A version mismatch now says whose version is the newer.
* **The technical text goes to the log** (standard error), as `network: ...`.
* **A host sends the same reasons as before**, and the guest puts them into words. So hosts of older versions read well too.

## Checked

* Every kind of error on every occasion gives plain text (a test); over real sockets: the host quitting before and during the race choice, nobody at the
  address, another program there, a relay that is not running, an older version, other rule files, a full game.
* Pictures of the set-up screen and the chat panel at 1280x800 with the longest lines: they fit.
* Not seen in a running game: a turn that comes out different, and orders that do not match. Their sentences are tested, not provoked.

## Left

* `--host` and `--join` on the command line still print the technical text on the console.
* The set-up screen says "Hosting ... on 0.0.0.0:25711." when a game is created; the address there helps nobody. It is no error, so it was left.
* What [the thread on hydroponic farms](../farm-losses/handoff.md), the threads before it and those they name list under "Left" stands.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* A new error that reaches the window must go through `net_words` (`logged` writes the technical text). `every_error_is_put_into_plain_words` checks the sentences,
  not that they are used.
* The chat panel shows three lines and the last is "The game goes on here alone; save it to keep it.": a stopped game has two for the reason.
