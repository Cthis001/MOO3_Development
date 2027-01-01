# Handoff: players who freeze for a while in a network game (row 4.23), 2027-01-01

## What this thread did

[Plan and decisions](../../plans/frozen-players.md). `PROTOCOL` is 164 for one new message (`PlayerQuiet`). No turn rule changed, so
`PastRules` has nothing new. `rules-164.moo3save` and `rules-164-v13.moo3save` hold this build's own play, as a raised number needs.

* **A player who stalls keeps the seat for a minute**, as the host does already. It was 15 seconds. A closed connection still
  counts at once. The lobby keeps 15 seconds: who is dropped there joins again in a moment.
* **Everybody is told** after 10 seconds who does not answer, when they do again, and who has gone: in the chat panel, in the list
  of who has ended the turn, and in a line over the scheduler, bombardment, ground and battle screens, which have no chat.
* **Two silent players cost one minute**, not two: the host listens to all at once.
* **The box "Network connection lost." says what happens now** and how to join again. It was dimmed behind the box.
* **Who comes back in the middle of a turn reads why they wait**: "The others are in the middle of a turn. You come in when its
  battles are over, which can take some minutes."
* **Who comes back while their old seat is still silent gets it at once** (same name), where they would have waited out the minute.
* **A player who was dropped hears it at once, also while the others fight a battle.** Through a relay (or with several players on
  one PC) the host held them at the door until the battle was over, and they fought on for 30 seconds in one that no longer counted.
* **A host that wakes inside a battle hears at once that the others play on without it** (a follow-up, after PR 910). It asked only
  when its battles were over, up to ten minutes later. If nobody plays on, its battle goes on as it stands.

## Seen in windows

Three windows on one PC, a staged battle, one process stopped from outside:

* A guest stopped for 20 s: everybody reads it, and it plays on. For over a minute in the battle: dropped, the others read so, it is told
  within 5 s of waking, comes back, and the game goes on. The three saves two turns later differ in no more than two bytes.
* The host stopped for 20 s in the battle: the guests read it, and the battle goes on. For good: within 70 s the next player hosts
  and the battle starts again. The old host, started again, joined by address and played two turns with them.
* The box at 800x600, and the line on the bombardment and ground combat screens.
* Not in windows: the follow-up for a host that wakes in a battle (tests only), and a dropped guest through a relay. Not tried: two PCs, a
  pulled cable.

## What the original does

Read in its code, not watched ([notes](../../reverse-engineering/turn-and-multiplayer.md#a-player-who-says-nothing)): it waits for a
silent player without limit and tells nobody. Only a closed connection ends their part.

**A battle after a general retreat** (GAME1686, turn 40, Eridani) was left alone: three system ships ("Hawk Defense") stayed, as they
cannot retreat, and kept it open. The original has the same rule (`0x544d10`; [notes](../../reverse-engineering/combat-and-columns.md)). Played
again with a retreat of all task forces at 10 s, the side without system ships is away at 25 s and the battle closes at 36.8 s; the
side with them fights on until the clock ends.

## What QA should check, between two PCs

All PCs need the same build: an older one is refused. Play a 1.3 game with a host and two guests (two guests may be on one PC). "Freeze"
means to stop the game's process from outside and let it go on: on Linux `kill -STOP <id>`, later `kill -CONT <id>`; only ever your own copy.

| # | Do | The others should read | The frozen player should see |
|---|---|---|---|
| 1 | Freeze a guest for 30 s while orders are given, the others press TURN | After about 10 s "... is not answering. After a minute the computer plays their empire.", "(not answering)" in the list of who has ended the turn; later "... is answering again." | Carries on, loses nothing |
| 2 | The same for 90 s | After a minute "... has disconnected. Empire is reverting to AI control."; the turn runs | "Network connection lost.", with how to join again in the same box |
| 3 | Join again after 2 from MULTI-PLAYER, between turns | They are back | Their own empire |
| 4 | Freeze a guest for 30 s in the Combat Scheduler, then once in the battle | The line of 1 over that screen; the battle waits for nobody longer than the minute | Carries on |
| 5 | Freeze a guest for 90 s in the battle | The lines of 1 and 2 over the battle | The box within some seconds of waking, not at the battle's end |
| 6 | Join again after 5 while the battle still runs | Nothing until the turn is over | "The others are in the middle of a turn. You come in when its battles are over, which can take some minutes.", then their own empire |
| 7 | Freeze the host for 30 s in a battle | "... hosts the game and is not answering. After a minute the game goes on without them.", then "... is answering again." | Carries on |
| 8 | **Not yet seen in windows:** freeze the host for 100 s in a battle with two guests, then let it go on | After about a minute the next player hosts and the battle starts again | The box soon after waking (it may ask for up to 15 s first), not when its battles are over. It can then join the new host |
| 9 | The same as 8 with one guest whose game was closed meanwhile | n/a | Nobody plays on: its battle goes on as it stands |
| 10 | Close a guest's game in a battle | At once that they have gone | n/a |
| 11 | Pull the network cable of a guest for 30 s, then for 90 s; let a PC sleep for 30 s, then 90 s | As 1 and 2; a broken connection may count sooner | As 1 and 2 |

After each: play two more turns. The autosaves of all players are the same but for one or two bytes, as before.

## Left, as leads

* On the map and the other full screens only the chat tab's blinking says it, as for any chat line.
* While somebody waits at the door, the setup screen still has "Waiting for the host to start" over its buttons.
* On the scheduler the line stands close under the buttons. There is no other free strip.
* On the ground combat screen it covers part of the last visible row of the unit table while it is up.

## Traps

* A battle staged by a patch is not in the save. Who joins again builds the game without it, finds another result, and tries all
  older rules ("Loading Game" for minutes). Stage it in the game's first state, as `C:\Users\c_thi\MOO3_RE\frozen-live\patch.py` does.
* `frozen-live\fl.py` runs three windows and stops one of them from outside; `s1.py` to `s16.py` are the cases. On one PC a new host can only take over if
  the old one has an address of its own (`MOO3_AT=127.0.0.2` in the staged build, see `s14.py`).
