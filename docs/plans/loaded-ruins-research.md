# Plan: the Technology screen's figures on a loaded save (row 7.14)

QA copy B (2026-12-28, build 97f82d0d) loaded the original's own saves in both games:

| | Original | Port |
|---|---|---|
| Research points expected next turn, custom Klackon, turns 1, 2, 4 and 5 | 36, 50, 48, 48 | 31, 45, 43, 43 |
| Research split on turn 1, custom Klackon | 15/16/19/16/15/19 | 16/17/17/14/20/16 |
| Research split on turn 1, Ithkul | 18/18/18/16/19/11 | 17/18/17/16/16/16 |

## Steps

1. Load each save under many dice: which figures move?
2. For what no dice give, print what the estimate is made of and find the missing part.
3. A failing test on the real saves, then the fix.
4. A turn rule gets network protocol 84 (83 is another change's) and a `PastRules` field.
5. Tests, `driver.sh parity`, notes, one pull request.

## Outcome

**The expected research was a fault, and not the custom picks'. The split is chance.**

* **Expected research** was 5 short with any dice. KLACKON found a ruin in this galaxy (star 48), which gives 5 research a turn
  (`AddReseE+=5`) until it runs out. The original fills every empire's list of effects as a game is loaded (`0x4ac6c0`);
  the port did so for leaders, governments, technologies and events, and for ruins only in the turn. So the figure was right a
  turn later. The Ithkul's own empire had found no ruin, so its figures agreed. Now 36, 50, 48 and 48.
* **Computer empires got nothing from ruins they had found, on every turn after the load.** The save names a ruin's finder by
  slot (24 to 31 for computer empires), and the port took the number for its own empire's. The original's turn 1 saves show the 5
  in the finder's research: Enotrik (slot 25) on the Klackon save, Aerii (slot 24) on the Ithkul one. This does change turns:
  protocol 84, `PastRules::loads_ruins_by_slot` for games begun before.
* **The split** is even (17/17/17/17/16/16) in both turn 1 saves. As the loaded turn opens, the player's research ministry nudges
  it by dice, on turn 1 only (`0x6585a0`), in both games. The original's next save holds the split it showed. Over 300 dice the port
  gave 236 and 235 different splits, and every one of the original's twelve figures is among those its school got. Nothing changed.
