# Handoff: a save from a newer version is refused at once (row 7.1), 2027-01-01

## What this thread did

[Plan, limits and the two smaller findings](../../plans/newer-saves-refused.md). No protocol, no turn rule, nothing in a save changed.

* `SaveGame::open` plays the last turn of a newer build's save once, by today's rules. If it fits, the game opens; if not, the window says at once that the
  save comes from a newer version and that the game needs an update. It used to try every older build's rules, 27 minutes at turn 341.
* LOAD GAME says it in a line under its list. RESUME GAME, hosting and joining say it in the lobby's lines (`net_words::SAVE_NEWER`).
* Newer files that this build cannot read are in the list now, by name alone. They were left out before.

## Left

* **Not seen in a window:** the cloud has no copy of the original. See "For QA" below.
* **A limit, accepted:** a save of a branch's test build that had more rules than this one but lacked some of main's can be refused in the window.
  Only the long search finds the older rule that fits. Open it with `moo3-client --load`, which still tries everything and can take many minutes.

* What the threads before this one list under "Left" stands.

## For QA

The save must come from a build with a later rule than the build under test: the first build with this change, and a save of a later one (protocol
169 and on) whose last turn the new rule changed. An older build can't show it, and a save that fits simply opens.

1. LOAD GAME, pick the save, LOAD. The heading becomes COULD NOT LOAD THAT GAME. Under the list, above the buttons, stands: "That saved game comes
   from a newer version of the game. Update the game to play it on." Look at its place and size, that it is whole and that it clears the buttons.
2. Picking another save takes the line away.
3. It should come about as fast as a good save of that turn opens. Please write down the time for a late one (turn 300 or so): it was 27 minutes.
4. MULTI-PLAYER, RESUME GAME, the same save, CREATE: the same sentence stands in the lobby's lines.
5. A newer save with an order the older build does not know is in the list with turn and race left blank, and LOAD says the same.

## Traps

* **Never test only the note.** A higher count says that the save may not open, not that it cannot: 1.3's rules leave the original's games alone.
* `replay_started` still tries everything. What a player waits for goes through `open`.
* The reason is known by its words (`moo3_net::NEWER` in the error). An error for a save that an update would open must hold them.
