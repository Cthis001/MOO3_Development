# Plan: besieging troops that seemed to vanish (row 4.6)

QA, two players, build 5df7509f: 5 units that held one region of Phoelix VI were gone a turn later, with no ground battle and no SitRep line. It happened
twice from the same save.

## Steps

1. Play QA's save on and print the troops, regions and reserve after every step of the turn.
2. Find the step that takes the troops away, and set it beside the original's code and saves.
3. Correct it if the original does otherwise; else find why QA saw it as it did.
4. A test, the notes, one pull request.

## Outcome

| | Turn 95 played (QA: "invasion has failed") | Turn 96 played |
|---|---|---|
| On the planet before | 5 units, 1 region of 7 held | none |
| Ground battle | 5 units against 4 militia: the region is lost, 4 units left | none |
| Reserve before and after | 3 (one more is built), then 8 | 8, then 8 |
| SitRep | "Your invasion has failed" | nothing of it, rightly |

* The step is the ground battle. A side left with no region is beaten, however many units it has left, and its forces break up into the reserve
  (`0x595400`, `0x5952b0`, `0x59d920`). The port does the same. Neither the bombardment nor the planet's few people have a part in it.
* It is one rule for games alone and network games.
* The save holds the state from before its last turn. QA's reader stops there, so it showed the 5 units and the reserve of 3 while the game was
  already past that battle.
* After resuming, the SitRep was empty in a network game, though a game alone opens on the last turn's news, and the original's saves keep it. So nothing told
  QA of the battle. The last turn's report was made on loading and dropped. It is kept now.
