# Plan: the players who stay notice who hosts now (row 4.15)

QA, three copies on one PC, build 5f9b51e5 (2026-12-31): the host's empire falls, the next player
hosts and the third connects to it.

## What is wrong

1. The lines that the host left and who hosts now are in the chat panel, which is shut. Its tab blinks,
   as the original's does for any line, and that was not noticed.
2. The new host's chat says that the third player "has rejoined the game", who never left.

## Causes

1. The original never opens the panel by itself (`0x4516b0`), but it has no change of host either: there the
   game ends with the host, with a box. So it has no words and no way for this.
2. The line came from two places: the host's word that somebody came in (`News::Back`), and a comparison of the
   empires before and after a turn. A saved game can hold a player's empire as the computer's (they were away
   when it was saved; QA's was made so by hand). All its players sit down together, the first turn gives
   that empire back, and the comparison took it for a return.

## Steps

1. The change of host is news of its own (`News::Hosts`, inside this program, no network message), and opens the
   chat panel, as a stopped game does. A line that comes while the turn is out, or while the player types in a
   box, waits for the turn to open. The panel shuts with the next turn, or at its tab or key. All other
   lines only make the tab blink, as in the original.
2. The words: "You host the game now; it goes on as before." and "<empire> hosts the game now; it goes on as before."
3. "Has rejoined" comes from the host's word alone.
4. Tests; three windows; documents, plan row, handoff; merge on green Windows and Linux.

No turn rule and no message between computers changes, so `PROTOCOL` stays.

## Outcome (2026-12-31, three windows on Windows 11)

A game of three; the third player goes, a turn is played, and all three go on with that save. After its first turn the host leaves.

* The old build: only the tab blinks in both windows. Opened by hand, the new host's panel says that the third player
  "has rejoined the game".
* The new build: the panel is open in both windows at once, with the two lines, and no "rejoined". It is shut again after
  the next turn. With the new host already waiting in a turn, its waiting screen shows the lines and the panel is
  open as the turn opens.
