# Plan: beams at Tania with the enemy from the south-west (row 8.1)

Written 2026-12-28. QA (build 6c954e47, counted by eye from films at 10 pictures a second): 603 to 640 beams in the
port, 769 to 817 in three films of the original. First hit at 12 s in both, our fleet gone at 35 s against 36 to 37.

## Steps

1. Make sure the counts mean the same: how long a beam stays drawn in each game, and what a count at 10 pictures a
   second makes of shots that are close together.
2. Count every shot shown, by who fires at whom and by second, in the recordings of the running original that start in
   the east (the screen's south-west) and in the port over 96 dice.
3. Trace what differs to its rule or drawing in the original's code. One cause at a time.
4. If it is a fault, a failing test first, then the fix: drawing alone if drawing explains it. A turn rule needs a new
   protocol, the old rule kept for older saves, and `driver.sh parity`.
5. If it is chance or the way of counting, write that down and change nothing.
6. Notes, plan row, handoff.

## What was found

* **The counts mean the same thing, for beams.** The three recordings from this side (`MOO3_RE/beams81` s5 and s6, `near81` s25)
  have 697, 780 and 831 thin beams (looks 101, 102 and 106), which is what QA counted in its films. Bolts are not in it. A red beam
  lasts 0.25 seconds and a blue one 0.5 in both games.
* **Both fire as many.** All shots, no missiles, by who fires at whom:

| | Original, 3 battles | Port fired, 13 dice | Port shown before | Port shown now |
|---|---|---|---|---|
| their fighters at our ships | 568, 683, 728 | 682 | 676 | 682 |
| our ships at their fighters | 314, 227, 291 | 268 | 238 | 265 |
| their ships at our fighters | 176, 159, 153 | 173 | 71 | 166 |
| their ships at our ships | 101, 74, 65 | 70 | 63 | 70 |
| at and from planets | 85, 64, 83 | 73 | 65 | 65 |
| all | 1244, 1207, 1320 | 1272 (1194 to 1361) | 1115 | 1254 |
| thin beams alone | 697, 780, 831 | 765 (706 to 845) | 742 | 762 |

* **The original draws all it fires.** In s25 beams were on the screen for 339 beam-seconds; 831 beams at the table's durations make 330.
* **First fault.** The original marks a ship lost only as the shot that ended it is shown (`0x538ea0`), up to two seconds after the
  rules have it lost, and takes it away when its explosion is over (`0x533050`). The port took it away at the rules' moment, so
  what else was fired at it, or by it, found nobody.
* **Second fault.** The original's clock for a beam or bolt starts as it is first drawn (`0x52aec1`, `0x52a1b1`). The port counted from
  the moment it went off. At 5 pictures a second and a film of 10, only 636 of 742 beams were seen at more than half their light;
  now all are.
* QA's five samples are one battle (the save's own dice), which fires 714 beams, fewer than most.

## Result

Both changed, in drawing only. The rules' shots, losses and lengths over 96 battles are the same byte for byte, so there is no new
protocol and `driver.sh parity` has nothing to compare.
