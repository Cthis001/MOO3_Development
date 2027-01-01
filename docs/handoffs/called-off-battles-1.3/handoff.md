# Handoff: a battle nobody fought costs no planet in 1.3 (row 10.9), 2026-12-31

## What this thread did

[Plan](../../plans/called-off-battles-1.3.md). Network protocol 149 (147 is the Senate laws', 148 tribute's).

* In a game of 1.3 a battle that the missions called off bars nobody from a planet won in another battle at the star. One lost,
  drawn or timed out still does (`bombardment::won`).
* No troops land while a third empire blockades, unless it is the winner's ally or the winner beat it this turn
  (`bombardment::blockaded`, cthis's condition). Peace or a lesser treaty with the winner does not open the way. The page
  greys LAND TROOPS and LAND ALL TROOPS, and the computer acts as with no troops aboard.
* A star's later battle goes by the ships still there, in its strengths and its winner (`battle::fight_scheduled_battles`, `plan`).
* Games of the original's play as before. 1.3 games begun on protocol 145 to 148 load by `PastRules::called_off_counts_as_lost`.
* The kept 1.3 game (`rules-149-v13.moo3save`) begins with a planet won beside a battle called off. It is called "Kept with tribute
  and no combat"; the kept 1.3 saves of 147 and 148 keep their own starts.

## Left, as leads

* A fleet without peace or a treaty with a planet's owner is never offered Hold there, only Blockade or Assault, and Intercept when the
  owner has a fleet. So a third fleet that merely stands by mostly counts as blockading, and the winner bombards but does not land.
* The page does not say why the landings are grey.

## Traps

* The computer sets its own border policies in the turn, so a staged holy war does not last to the battle. The kept game orders its
  missions instead (`battle_orders.missions`).
* Computers' battles among themselves are never called off, so a blockade is told by the mission in the schedule, not by what came
  of the battle. `StarSystem::blockaded` is set for both sides of every called-off battle: do not ask it.
* Empires that have met without a treaty fight (`Diplomacy::hostile`). A test that wants a third fleet out of a battle needs an
  enforced peace.
