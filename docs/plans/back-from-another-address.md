# Plan: a player back from another address is found when they host next (rows 4.7, 4.18)

Read in the code during the work on [a player just back](rejoined-player-new-host.md), never played: the others know a
returned player's old address only. If that one is to host next, are they found?

## What the code does (main 54b16c51)

* The start message names the address the host saw each player at. The host notes a returned player's new one, and tells it only to
  those who come back later.
* The others hear "is back" (`PlayerJoined`) without an address. When the host is lost they try the old address for 15 seconds or
  more, then the next in line, which can be themselves.

## The original

It has no change of host: its game ends with the host. So it has no rule to keep to.

## Steps

1. A test on the code as it is: the second of three players comes back from elsewhere, and the host goes.
2. If it is real: a message with the address, sent to all at the table as the player is let in. An older build cannot read it, so the
   `PROTOCOL` number goes up (144; 143 was given to other work).
3. The same from a new host for those who took over with it: one of them may have moved too.
4. A player whom the host sees at a loopback address is on the host's machine: the others take the address they reached the host at.
5. Three real windows, old build and new; all tests; documents; merge on green Windows and Linux.

## Outcome (2026-12-31, three windows on Windows 11)

A game of three. The second player joins by an address at which nobody hosts later, goes, a turn is played, they come back from the
PC's own address, and the host leaves before the next turn is over.

* The build before: the third player knocks at the old address again and again, then both windows say "Network connection lost.",
  and each goes on in a game of their own.
* The new build, the host leaving between turns and while both wait in one: both windows say within 8 seconds who hosts now, and turns 3 and 4
  open in both. Nobody knocks at the old address.
* The test of step 1 fails without the change and passes with it.

Beside it: `two_players_just_back_go_on_in_one_game`, there since protocol 142, failed now and then (5 of 150 runs). A leaving host's
first player closes as soon as it hears the goodbye, and the host passed that on as "has left" to the other before saying goodbye there.
Whoever had just come back was then left out again. Now a machine that leaves says of nobody else that they have gone: none of
240 runs fails.
