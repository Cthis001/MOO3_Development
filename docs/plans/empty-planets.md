# Plan: a planet bombed to population 0, and one nobody owns any more (row 9.99)

QA loaded `qaB70_empty_planet_t221.gam`: Achird I, ours with "0 / 64" people, was gone after one
turn in the port, while the original still held it on turns 223, 225 and 227.

1. Read the save's bytes for Achird I and the ownership check (`0x69c8b0`) again: when does an
   empty planet leave its owner?
2. Play that save in the original and in the port with many dice, every battle ceded, and count how
   often Achird I is bombed and lost.
3. Set the "struck" counter (`+0x78`) of every planet in pairs of saves a turn apart against the port.
4. For what really differs: a failing test, the rule, the old rule in `PastRules`, protocol 98 and its
   kept save.
5. `driver.sh parity`, the notes, the handoff, merge on green.

## Outcome (2026-12-29)

* **Achird I is lost in the original too.** It was not empty in the save: 0.16 people were left, shown
  as 0. In 19 games played on in the original it was gone on the next turn in all 19; in the port in 82%
  of 60. The ownership check already matched. Why QA's own run kept it is not known.
* **The struck counter** stands still on a planet nobody owns, so migrants never choose it again. The
  port let it run down (bug 219, kept).
* **Colony ships** do settle such planets. The port kept them off when an enemy task force that had
  retreated was still at the star; the original does not count those. One turn from each of the original's
  saves, the port settles 58 of the 99 planets the original does, 9 before, and 7 it does not, as before.
* **Left:** the computers bomb Achird's planets in another order. The original's go I, IV, III, then II
  and VI, much the same in every game; the port's I, VI, III, II, IV.
