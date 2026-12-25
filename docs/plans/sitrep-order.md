# SitRep reports in the original's order (8.8)

Goal: a turn's SitRep lists its reports in the order the original does.

QA (copy B, round 47) saw espionage before construction on every turn the
port plays; a SitRep loaded from an original save was right.

## Cause

The original has no sort: a report goes at the end of its priority's list
(`0x5879a0`), and the screen joins the four lists (`0x5880b0`). So the order
is the order of the turn. 67 original saves (KLACKON, turns 200 to 209) and
the code agree on it. The port does planets' spending (planet slot 45, turn
step 5) inside its ageing step, after the spies' phases, and has smaller
differences of the same sort in the ageing step.

## Steps

1. `moo3_sim::reports::Steps`: the turn notes which of the original's steps
   the reports from here on belong to, and at the end puts them in that order.
   The turn itself does not change: no rule, dice, hash or save.
2. Construction and what planets scrap go planet by planet, in the order the
   empire gained them (all 67 saves), and what military grants finish comes
   after, in the order it was finished.
3. Tests: the sort, one played turn, and military grants' order.
4. Compare with the original's saves on the PC, and try it in the client.
5. Notes in `docs/reverse-engineering/sitreps.md`, plan row 8.8, handoff.
