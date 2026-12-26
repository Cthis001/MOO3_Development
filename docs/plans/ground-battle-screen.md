# Plan: the ground battle's screen against the original (part of row 8.2)

QA's pictures of one landing on turn 202, in both games from the same save, and a two-player
game of the port.

## Steps

1. Read the original's rule for each difference.
2. The militia's strength: port the rule; protocol 54, `PastRules::militia_bear_own_arms`, a
   kept save.
3. The screen: the count-down, the planet, the small things.
4. The battle report that stays blank in a two-player game.
5. Tests, the whole test suite, `driver.sh parity`; pictures of the port beside QA's.
6. Write up, handoff, merge on green Windows and Linux.

## What was found

| QA saw | The original | The port now |
|---|---|---|
| militia 7/70 there, 7/77 here | militia are made for the attacker's empire, so its equipment counts (`0x596c51`) | the same (bug 198) |
| the table goes from 22/480 to 21/468 as the report plays; ours stays | counts and strengths move with the report's time (`0x595670`, `0x5957a0`) | the same, and the map's shares |
| the planet too dark | a narrow dark band, never under 10 of 32 (`0x4f4350`) | the same |
| COMPLETE beside its check mark | under it (`0x486100`) | the same |
| specials "None" | blank | blank |
| no "Notes:" line, "Turns contested" in the header | the list has its own heading and bar; the turns have their own place (`0x442d60`, `0x599ef0`) | the same |
| the opponent's name white | a computer has given its orders, so green (`0x4688d0`) | the same |
| grid lines look different | the same dots | no change: QA's window was not 800 by 600 |
| the computer's battle plan | drawn by `0x595080` | no change: already the same draw |
| 24 buildings against 23 | destroyed ones are not counted (`0x43e140`) | no change: inferred to come from the space battle before it (row 8.1) |
| two players: report blank after READY | - | the end of the space phase had cleared who the player is, which the report asked for; the window's own player is used now |
