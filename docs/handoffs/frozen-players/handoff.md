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

## What the original does

Read in its code, not watched ([notes](../../reverse-engineering/turn-and-multiplayer.md#a-player-who-says-nothing)): it waits for a
silent player without limit and tells nobody. Only a closed connection ends their part.

**A battle after a general retreat** (GAME1686, turn 40, Eridani) was left alone: three system ships ("Hawk Defense") stayed, as they
cannot retreat, and kept it open. The original has the same rule (`0x544d10`; [notes](../../reverse-engineering/combat-and-columns.md)). Played
again with a retreat of all task forces at 10 s, the side without system ships is away at 25 s and the battle closes at 36.8 s; the
side with them fights on until the clock ends.

## What QA should check, between two PCs

* A player's PC stalls or sleeps for 20 to 50 seconds: on the map, in the scheduler, in a battle. They stay, and the others read so.
* More than a minute: the computer takes over, and the player can come back.
* The network cable pulled, for less and for more than a minute.
* All PCs need this build: an older one is refused.

## Left, as leads

* On the map and the other full screens only the chat tab's blinking says it, as for any chat line.
* While somebody waits at the door, the setup screen still has "Waiting for the host to start" over its buttons.
* On the scheduler the line stands close under the buttons. There is no other free strip.

## Traps

* **Written before protocols 161 to 163 were in.** Once main has them and is merged in here, `rules-164*.moo3save` have to be written again (delete
  both, then `cargo test -p moo3-net --test saves -- --ignored --exact write_a_save`), as 1.3's rules change with them. Nobody has saves of 164 before the merge.
* A battle staged by a patch is not in the save. Who joins again builds the game without it, finds another result, and tries all
  older rules ("Loading Game" for minutes). Stage it in the game's first state, as `C:\Users\c_thi\MOO3_RE\frozen-live\patch.py` does.
* `frozen-live\fl.py` runs three windows and stops one of them from outside; `s1.py` to `s5.py` are the cases.
