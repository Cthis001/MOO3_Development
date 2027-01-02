# Handoff: ships sent are counted properly in 1.3 (row 10.26), 2027-01-02

## What this thread did

[Plan, with the five rules and the figures](../../plans/count-settlers-1.3.md). Network protocol 176.

* In a game of 1.3 a planet on the Send Colony Ship list keeps a true percent: the people there and the ships on their way, counted anew as every
  turn opens and each time a ship is sent or ends. So lost ships are replaced, the percent stops at 250, and a migration target leaves it alone.
* An outpost target opens again when its system ship is lost too.
* A task force that got away from a battle is neither sent nor counted.
* A computer's troop transports at the star its warships there pick stay in its count, so only what is short follows them.
* Beside a star it has not explored a computer counts the colonies of the empires it has met.
* A game of the original's is as it was: same hashes, same dice. Earlier 1.3 games load by `PastRules::settlers_miscounted`.

## For the next threads

* **Only a person's screens fill the two lists.** Bugs 43, 153, 154 and 155 show for a person, or a computer that plays on for one. Computer
  empires themselves notice the transports and the neighbours only.
* `targets::recount` is the one place that says what counts as on its way. Anything new that settles has to show there.
* `settling::Unexplored` says which colonies at unexplored stars an empire knows of.
* The military looks only at the task forces made since its last orders (bug 104), so transports it sent earlier are in no count, in either version.
* `settler_games.rs` needs `MOO3_INSTALL_DIR`: on the made-up rules no empire settles. On the original's data 40 games show no effect on how computers expand (the plan has the figures).

## Left, as leads

* A planet the military itself sent a **system** colony ship to (`Empire::settling`) stays taken until somebody owns it, even when the ship was
  lost: computer empires never try it again. It is the original's, but in no row of the bug list.
* Whose climate decides the share of a ship that carries another people is not checked (`0x6257e0`): the port takes the empire's own. In 1.3 the
  count puts that right once they have landed.

## What QA can check

All of it by hand on the PLANETS tab, since only a person's lists are changed. Have a game of 1.3 and, for the other column, one of the original's rules
from the same seed. Colonization policy OFF, so that no adviser sends ships elsewhere. Pick target planets whose climate is **green** for your people:
one colony ship is then a whole colony (110%); on a yellow one it is 65% or 80%, and two ships go by right. Use a free planet in
another system, a few turns away, whose system you have explored. The military sends ships as a turn opens, so look one END TURN after each step.

| | Do | Version 1.3 | Original |
|---|---|---|---|
| 1 | Build two colony ships. Pick one planet, press Send Colony Ship, END TURN | One ship leaves as a task force, the other waits | The same |
| 2 | While it is under way pick the same planet, press Set Migration, END TURN | The second ship still waits | The second ship leaves for the same planet |
| 3 | From step 1 again: let the task force be destroyed on its way (list a planet beside a monster, a guardian or an enemy's fleet), then END TURN twice | The second ship leaves for the planet | The second ship never leaves, though the planet is still marked |
| 4 | From step 1 again: FLEETS, pick the task force, disband it, END TURN twice | A ship leaves for the planet again | The same |
| 5 | The same as 3 with an outpost ship and Send Outpost Ship | The next outpost ship leaves | The same |
| 6 | Wait until the colony stands | The planet loses its mark | The same |
| 7 | Save and load between the steps of 2 and 3 | The same as without | The same |

Computer empires: nothing to see on one turn. A computer that sends two lots of transports to one system a few turns apart is not a fault (bug 104).
