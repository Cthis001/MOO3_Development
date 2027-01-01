# Handoff: a save from a newer version is refused at once (row 7.1), 2027-01-01

## What this thread did

[Plan, limits and the two smaller findings](../../plans/newer-saves-refused.md). No protocol, no turn rule, nothing in a save changed.

* `SaveGame::open` plays the last turn of a newer build's save once, by today's rules. If it fits, the game opens; if not, the window says at once that the
  save comes from a newer version and that the game needs an update. It used to try every older build's rules, 27 minutes at turn 341.
* LOAD GAME says it in a line under its list. RESUME GAME, hosting and joining say it in the lobby's lines (`net_words::SAVE_NEWER`).
* Newer files that this build cannot read are in the list now, by name alone. They were left out before.

## Left

* **Not seen in a window:** the cloud has no copy of the original. QA should look at the line under LOAD GAME's list (`Panel::advice_drawn`):
  its place, its size, and that it clears the buttons. Any newer save shows it once a build with a later rule exists.
* A save of a branch that lacked some of main's rules can be refused in the window and still open with `moo3-client --load`.
* What the threads before this one list under "Left" stands.

## Traps

* **Never test only the note.** A higher count says that the save may not open, not that it cannot: 1.3's rules leave the original's games alone.
* `replay_started` still tries everything. What a player waits for goes through `open`.
* The reason is known by its words (`moo3_net::NEWER` in the error). An error for a save that an update would open must hold them.
