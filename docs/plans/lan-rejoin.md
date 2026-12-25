# Plan: back into a running game over LAN, and QA's small multi-player faults (row 4.12)

QA played two copies on one PC (2026-12-25, build 60602cc, sections 172 to 175).

## Causes

1. The LAN beacon belongs to the setup screen: it stops as the game starts, and the
   list leaves out games marked as started. The way back in (`net::Door`) keeps
   listening on TCP, but nothing says so on the network. A player who takes over
   hosting never had a beacon.
2. Everyone starts as `Player`. The line for a player who is back goes into the chat
   panel, which stays shut while a screen is up (the SitRep is, as a turn opens). The
   panel's tab is drawn but takes no click.
3. The setup screen's message box draws each line whole, whatever its width. The
   beacon is told 31 seats for every game. A network game drops the notes a save says
   were seen.
4. The host's message names the TCP port only.

## Steps

1. `moo3_net::Listing`: a beacon that is tried again until its port is free, and what
   it says. The lobby owns it, then the `Door`, so it answers through the whole game:
   players at the table of players in all, `started`. A new host opens one when the old
   host was on the local network.
2. The list shows running games, marked. Two dropped players each get their own
   empire back when their name is their empire's.
3. The lobby gives a name already taken a number (`Player 2`), on the race screen too.
   No account name is read: a new player is `Name` and a number, as in the original.
4. The chat panel as the original's (step 7 found): it never opens by itself, its tab is
   always there and blinks for a new line, and a click on it opens or shuts the panel.
   A returning player is a person on the waiting screen at once.
5. The message box wraps by the drawn width; the seats told are the game's own; seen
   notes come from the player's own saves of the game, else from the host's save.
6. The host's message names UDP 25711 for the LAN search.
7. See what the original does for each (its code, on the PC), and write it down.
8. Tests; two clients on one PC: drop, scan, rejoin, host lost, resume. Plan row,
   handoff, PR, merge on green Windows and Linux.

No turn rule, state hash or `PROTOCOL` changes: the beacon's answer keeps its layout.
