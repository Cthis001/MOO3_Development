# Plan: a returning player sees the turn as it stands, under their own name (row 4.18)

QA with three PCs, build 122077ed (2026-12-28).

## What is wrong

1. **Who has ended the turn.** BOT3 ended turn 11, then WIN rejoined, and WIN's Empire Turn Commands
   showed BOT3 red. The host passes each player's commit on as it comes, but a player who comes later was
   sent only the game (`Door::admit`).
2. **The name.** After a restart the join box offered `Name4156`, not the name used last. The name was saved
   on joining and on creating a game. But a network game started on the default options
   (`App::open_network` makes the screens anew), and ticking DON'T SHOW MASTER'S NOTES wrote those over
   the whole settings file: name, address, volumes and all. GAME OPTIONS did the same.
3. **Somebody else's empire.** With two players missing, one who came back under a made-up name got the
   first free empire, whoever's it was.
4. **The map**, zoomed right out after the rejoin. A program started straight on MULTI-PLAYER SETUP
   (`--multiplayer`) took the galaxy behind that screen for one the player had seen, and kept its view.

## What the original does

It keeps the name in `defaultNetworkName` when a game is made or joined, a made-up one too
(`ui-layouts.md`, "Names"). So remembering it is no departure. It has no way back into a running game, so
points 1 and 3 have nothing to follow.

## Steps

1. After the game, the host sends who has left or come back since the turn began and the commits it
   holds. These are messages every build reads, so `PROTOCOL` stays. No turn rule changes.
2. A network game keeps the player's options, and what GAME OPTIONS and the Master's Notes save leaves the
   name, address, relay and last race in the file alone (`Options::save_choices`).
3. A name that is a free empire's gets it. Any other name gets the only free empire, as before. With more than
   one free it is refused: a wrong empire plays on for its real owner with nobody told, while typing a
   name takes a moment. The refusal names the free empires.
4. Only a galaxy on show counts as seen, not the one behind the setup screen.
5. Tests, three windows, documents.

## Outcome (three windows on Windows 11)

* The second player ended the turn; the third was closed, started again and rejoined. The box offered its
  own name, no note came up again, and after END TURN the second player was green and the host red.
* The host and the third player were closed and the second took over. The old host came back as "Zed" and was
  told "Nobody called Zed has left this game. Type your empire's name as Your Name and join again: Name5905
  or Name2385". Under its own name, which the box offered, it got its own empire.
