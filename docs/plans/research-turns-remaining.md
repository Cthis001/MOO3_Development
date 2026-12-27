# Plan: TURNS REMAINING on the Research tab (row 7.14, QA item 337)

On the original's Trilarian turn 41 save the original shows Soil Enrichment 8, Missile Armor 10 and
Matter Conversion Module 14 turns; the port shows 1, 1 and 5, and is right. On the KLACKON turn 200
save both show 8. The project keeps what the original does, so the figure is copied.

## Cause

`0x560c50` adds a roll less 3 to the true figure. The project makes the roll once (`+0x48`, `0x55e400`)
and keeps it for life. The port left it out.

## Steps

1. Check the formula against the figure the original keeps in its own saves (`+0x38`).
2. Tests first: the formula, the range of the roll, the KLACKON save's 8, every project in the saves.
3. `Project::slack`: read from the original's saves, rolled beside the game's dice for new projects, so
   nothing else in a game changes. It is only shown, so it is not in the state hash.
4. The SitRep's overrun and sabotage lines use the same figure; look for other places that show it.
5. Picture the Research tab, all tests, notes, `original-bugs.md`, plan row, handoff, one pull request.
