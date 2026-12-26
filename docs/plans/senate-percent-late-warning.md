# Plan: Senate percent signs and a warning told twice (rows 8.5 and 8.8)

QA played one turn from the original's turn-1 HUMAN save (a Senate member) in the original
and in the port. At turn 2:

1. "Orion Database Standardization" ended "by 5%%." in the port, "by 5%." in the original,
   in both boxes of the bill's panel.
2. The port's SitRep said "we will be bankrupt in 8 turns" and "in 9 turns"; the
   original's only "in 9 turns".

## Found

**The percent sign.** The strings write it twice and the original's statement generator
makes one of two. `senate_screen::about` left both. The laws' closing words and proposals
(`LWnnCLS`, `LWnnPROP`) are the only shown texts with the fault. The install's other
strings with `%%` are either already made single (the Planets lists, the bombardment's
results, the shield's line, a region's growth), or not shown by the port
(`HOPTXT41`, `WOSTSRFT`), or built from figures (`TCHMSCHF`).

**The warning.** The turn-1 save's own SitRep holds "8 turns". The original empties its SitRep
as a turn ends (`0x4d0760` calls `0x587ca0`), so turn 2 has only its own line. The port
works the warning out again as it loads the save, kept it in `GameState::reports`, and
handed it out with the first turn played. A game just made did the same, and showed its
first turn's news on turn 2.

## Steps

1. A test for each, seen to fail.
2. `about` makes the sign single.
3. `GameState::advance` starts with no reports, so a leader hired as a game is made is told of on turn 1 too. What an empire given back to a person is
   told as its turn opens is dropped too, since that turn is ending.
4. The client lists the opening news in the SitRep of the game it opens, once if the save
   has it already.
5. Play QA's save again.

Reports are in no hash and no rule reads them, so `PROTOCOL` stays.
