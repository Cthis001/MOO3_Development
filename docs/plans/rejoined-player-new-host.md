# Plan: a player just back is not left out when the host goes (rows 4.7, 4.18)

Read in the code during the work on [who hosts now](new-host-noticed.md), never played: a player who rejoins has their
empire back only from the next turn on. If the host goes before that turn is played, are they left out?

## What the code does (main 9d13c5c0)

* `Successor::take_over` counts as still playing only people whose empire a person plays in the state. The empire of a
  player just back is the computer's in it.
* So the others do not wait for them, and the next host starts with its door open to strangers only: who comes
  saying "I take over with you" is told "the game has gone on", and their game stops.
* Two players just back do not know of each other, and would each host a game of their own.
* The same on the first turn of a saved game in which a player's empire was the computer's when it was saved.

## The original

It has no change of host: its game ends with the host ("Host Disconnected") and the players resume a save, which
seats them all again. So it has no rule to keep to; that everyone who is there goes on is the nearest to it.

## Steps

1. Tests that show it: one just back, both just back, between turns and in a turn, and a saved game.
2. Three real windows with today's build: one leaves, a turn, they come back, the host goes.
3. If it is real: every machine keeps who is away from the table, not only whose empire is the computer's. Who comes
   back is told who is away before they get the game. All then count the same people as playing.
4. Machines that count differently could split a game, so the `PROTOCOL` number goes up (142, reserved).
5. The same three windows with the new build; all tests; documents, plan row, handoff; merge on green Windows and Linux.

## Outcome (2026-12-31, three windows on Windows 11)

A game of three; the third player goes, a turn is played, they come back, and the host leaves before the next turn is over.

* The build before: "Network connection lost." in both windows. The second player hosts alone, and the third is told that no other
  player could take over.
* The new build, the host leaving between turns and while both wait in one: both windows say who hosts now, and turns 3 and 4
  open in both.
* The tests of step 1 fail without the change and pass with it.
