# Handoff: a new network game's start waits for nobody who is not in it (row 4.22), 2027-01-01

## What this thread did

[Plan, the original's code and the causes](../../plans/late-join-race-choice.md). `PROTOCOL`, the messages and the turn rules are as they
were.

* **Who joins after LAUNCH is refused**, and told: "The host has already launched this game. Nobody new can join it." The others'
  chat says who it was. Before, the lobby let them in, never asked them for a race, and waited for it for ever. The original
  leaves them out without a word (`0x4a86d0`, state 6; read, not played).
* **A player or host who is gone without a goodbye is noticed**: both lobbies now say "still here" as the game does. A guest is
  dropped after 15 seconds of silence, a host given up after 60. Before, they were waited for without end.
* **Somebody at the door who says nothing** held up the whole lobby for 10 seconds each. Each is heard on a thread of its own now.
* **A player lost in the moment START GAME is pressed** no longer ends the game for the host. They count as one who left.
* **Somebody just coming in as the game starts** reads the same words as above, where their connection broke off.
* **The race screen says who left** ("Bo left.", in the place of "SELECT A SPECIES:", until the next click).

## Tried

* Ten new tests (`net::tests::race_choice`, `choose_race`). Four of them failed before the fix, each for its cause.
* Three windows on one PC, by address. Old build: a third player joins after LAUNCH and all three wait. New build: the third is
  refused and the two play. With the third one's program stopped while choosing, and with its window closed, the two others
  play as well.
* Leaving before or after choosing, all guests leaving, and the host leaving were right before, and have tests now.

## Worth knowing

* An older build with the same `PROTOCOL` sends no "still here" in a lobby. It is waited for as before, not dropped.
* A player who loses the connection while choosing cannot come back into that game: the host has to create it again.

## Left, as leads

* Only the race screen says who left. START NEW GAME and RACE PICKS do not; the setup screen's chat has it.
* A player who stays and never chooses a race still holds everybody up, and the host cannot turn them out (the original has DENY in
  its lobby, before LAUNCH).
* A saved game is sent to each player in turn. One whose program stops in that very moment could hold up the host (read, not
  tried).
* Not played with a real cable pulled between two PCs.

## Traps

* Scripts that join by the first line of the LAN list can pick another computer's game. Join by address (127.0.0.1).
