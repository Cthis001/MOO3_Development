# Plan: nothing of a network game stays once it is over for a player (rows 4.6, 4.15)

QA, four runs in two windows on build 58fa6d51 (2026-12-31, `qaB_r107_connection_lost`). The guest is on its end
screen, the host quits. On the Multi-player screen the guest then gets "Network connection lost."; OK and Enter do nothing, Escape
goes to the menu, and the box is back on the next visit. In a new Quick Game OK does close it, and the old game's chat is still there.

## The original

The box belongs to a game that broke off (`0x4bdc00`, over the main menu). A game that has ended for the player has none.

## Causes, read in the code

1. On the end screen the network game still runs unless the player's empire fell. The host's leaving sets `Hud::net_lost`
   and writes chat lines there, unseen. Nothing clears them on any way out: the end screen's Quit, New Game... in GAME MENU, a save
   loaded from within the game, a new game.
2. `NetworkDisconnected_Error` is drawn over MULTI-PLAYER SETUP, but its OK is looked at only after the clicks of the
   screens before a game, and no key of theirs knows it.
3. The same ways out leave more behind: the host's time limit for the combat scheduler (`host_scheduler`) goes on in the next
   game, and so do the lists of who left, came back or committed.
4. A guest on CHOOSE PLAYER RACE whose lobby fails (the host quits) stays there with no lobby. CHOOSE RACE then leads to a
   game for one player, under a set-up screen that is still open. A game that cannot start leaves the set-up screen "hosting" or "joined".

## Steps

1. Reproduce with QA's save in two windows, old build.
2. `Hud::leave_network`: one place that forgets all of it. Called from the end screen's Quit, New Game..., a new game, a loaded save,
   and where the window lets go of the network game. A game that goes on alone does not pass there: its box and chat stay.
3. The box on a screen before the game: drawn there, takes the clicks before that screen, and OK, Enter and Escape close it.
   During a game it stays as it is ([lost-touch.md](lost-touch.md)).
4. A lobby that fails, or a game that cannot start, goes back to the set-up screen with the reason, as Cancel does.
5. Tests for each, then the same clicks in two windows with the new build, and the other ways out. Plan rows, handoff.

No message and no turn rule changes, so `PROTOCOL` stays.
