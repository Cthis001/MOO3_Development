# Handoff: weapons of a ground battle cost relations in 1.3 (row 10.16), 2027-01-01

## What this thread did

[Plan, with the figures](../../plans/ground-weapons-1.3.md). Network protocol 167.

* In a game of 1.3 a side that used nuclear, chemical or biological weapons in a ground battle may anger every empire in contact: `ground::anger`,
  by `MoralOutrage` rows 2 to 4, one roll a weapon. The chance in a hundred is the people living on the planet, twice that for chemical and
  three times for biological weapons. On its own planet a side has half the chance and half the cost.
* A game of the original's is as it was: same hashes, same dice. Earlier 1.3 games load by `PastRules::weapons_anger_nobody`.
* Our notes on `0x5bed30` were wrong: it takes the people who live on the planet, not those killed. Corrected in `ground-combat.md`. cthis had chosen
  by the notes, was asked again and took the people living there (2027-01-01).

## The games

12 seeds of 200 turns with eight computers, each with the rule, without it, and without it on other dice.

* About one use a game, nuclear only: 13 sides in 54 battles, and 11 in 43 on other dice. Half of the planets had under 2 people in the first, under 4 in the second.
* Anger to expect from those 24 uses: 2.4 times, one in ten games. It came once in the 12 seeds: four empires in contact fell 25 in
  `CRDipGon`, would not deal for a turn, and were back after three.
* Wars begun 36.9 a game without the rule and 0.1 more with it, alliances at the end 3.5 and 0.1 more: no more than chance.
* So it is felt by a person who uses them: all three on a world of 26 people are minded about nine times in ten (worked out, not played).

## For the next 1.3 threads

* **Dice of its own** (`streams::OUTRAGE`) keep a game the same turn for turn until the rule first acts, so one pair of games shows its effect.
* A test that takes `PastRules::ALL[0]` for a certain build breaks with the next rule: look for the field instead.
* The kept 1.3 game needed nothing new: a side of its first battle draws nuclear weapons by itself.

## Left, as leads

* `MoralOutrage` has a third column, `SenateBanned`, dearer by half. Nothing in the original reads it. In 1.3 the Senate's bans on
  these weapons act (row 10.2), so it could count there. Not built: cthis has not been asked.
* Nobody is told that the weapons angered anyone; the original has no report for it.

## What QA can check

In a new game of 1.3, land on a world of 20 people or more and authorize all three weapons before READY. Most times the other empires you
have met turn down what you ask the next turn or two. In a game of the original's nothing changes.
