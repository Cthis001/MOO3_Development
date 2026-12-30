# Handoff: the even battle at Ching (row 9.99), 2026-12-30

## What this thread did

[Plan and outcome](../../plans/ching-even-battle.md); write-up "What was destroyed the turn before" in
[planet-governor.md](../../reverse-engineering/planet-governor.md). Two turn rules: protocol 117.

* **What a revolt, a bombardment or an event destroys on a planet counts for its viceroy until the planet's next turn starts**, as in the
  original: he does not order the building again at once, and a destroyed area keeps its room
  (`planet_buildings::Ruin`, `PastRules::ruins_go_at_once`).
* That was turn 93 at Ching: the port's viceroy rebuilt a government area and Decomposition Centers with the points the original put in a
  missile ship, which was then ready for the battle and won it. Now the ship is ready, and 6 wins, in 30 of 40 dice (0 before); in the
  original in 6 of 10, and in the save.
* **A side in a battle first decides about breaking off as the battle starts, and counts its fighters in flight** in what it can do, as in
  the original (`battle::Watch::by_all`, `PastRules::retreats_by_ships`; "Retreats" in
  [combat-and-columns.md](../../reverse-engineering/combat-and-columns.md)). A carrier stays while its fighters live. The port decided five
  seconds in and by the ships' guns alone.
* That was part of turn 92 at Ching. The original's own result there is rare: played on from its save with 35 other dice it comes once, and
  empire 6 keeps the field in 3.

## For QA

Nothing to click. After a revolt destroys a building, the planet's viceroy orders it again a turn later than before. In a battle, the
computer's carriers may stay longer, and a side with no chance may turn away in its first seconds.

## Left

* **Empire 6 keeps the field on turn 92 at Ching** in 3 of 35 in the original and never in the port (0 of 40): after two of its task forces
  left, 7's force stops about 65 seconds in and does not go for the third. The plan above has the details.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* A thing in a save marked destroyed is not gone for everyone: some of the original's questions pass over the mark and some do not. The
  table is in the write-up above.
* Play the original itself on from a save with other dice before calling a difference a fault: its own save can be the rare one.
* A battle nobody plays runs about 17 times faster than the clock at `0x9c7098`. The battle's own clock is the double at `*(*(S+0x38)+4)`.
* A parity floor can fall though a rule is right: its saves are one throw of the dice each. The floor "battle ships" of the long game was set
  anew here; the original's replays of those battles agree with the port.
