# A new network game takes no more people than the original's (row 4.22)

QA, 2027-01-01: a new network game with eight people and four computer empires worked, but its lobby let a ninth
person in. A resumed game refuses whoever has no seat in it: "The game is full."

## What the original does

Read in `moo3.exe` (GOG v1.25):

* **LAUNCH takes 16 people, the host among them.** `0x4a88d0` walks the lobby's list, counts the accepted players from
  0 and takes one while the count is below `0x10` (`0x4a898f`: `cmp ebx, 0x10`, `jge 0x4a8a00`). Any further
  one loses the accepted mark (`0x4a8a00`) and is left out of the game, without a word. The host is in that list: `0x4a7be0`
  puts player 1 in first, and `0x4a7350` marks that one accepted at once.
* **Nothing turns anybody away before.** The socket takes up to 64 connections (`0x76ac10`), the lobby lists all
  (`0x4a7350`), and ACCEPT (`0x4a8410`) counts nobody. No text says that a game is full.
* **Computer empires take no person's seat.** The counter goes from 0 to 16 in a network game (`0x4be370`). People get the
  slots from 1 up (`0x4a88d0`), computers the last of the 32: from `0x20 - n` (`0x4c62d0`). With 16 of each, slot 16 is
  given twice; the port has no such clash.
* **"8" is only what was advertised**: `readme.txt` ("8 Player Network Play"), and `maxplayers` in what was sent to GameSpy
  (the field set to 8 at `0x7699a6`, and a fixed string at `0x93df51`). No code compares the players with it.
* **The list of games** shows a game's name alone; its answer to a search holds no numbers.

## Cause in the port

`host_lobby` (client `net.rs`) makes a new game's lobby with `MAX_EMPIRES - 1` = 31 seats, the room for all empires,
people and computers. A person is refused only when none of them is open. The LAN list is told the same 31, and
`search.rs` hides it as "1 joined".

## Steps

1. Tests that fail: the 17th person is refused and disturbs nobody, a seat is free again once somebody leaves, a new
   game is listed with its 16 seats.
2. `moo3_net::lobby::MAX_PEOPLE` = 16. `host_lobby` keeps the empires' seats (31, so that computers have theirs) apart
   from the people's (16, or as many as the saved game has), and refuses by the second.
3. The LAN list: "(1 of 16)", "(16 of 16)" when full, as a saved game's. The host's chat says who found no room, as
   it does for other refusals.
4. Tests that must go on passing: rejoining, also after a change of host, resumed games' seats; new: eight people with four
   computer empires.

`PROTOCOL`, the messages and the turn rules stay as they are.
