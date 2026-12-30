# Handoff: computer empires' attacks and trades (rows 7.4 and 7.8), 2026-12-30

## What this thread did

[Plan and outcome](../../plans/computer-attacks.md). Network protocol 115, two faults put right, both measured in new games with 8 computers
(13 of the original's against 24 of the port's):

* **In a new game no computer could attack a home star**, nor get past one. The original puts every home among its owner's border and
  threatened stars as it makes the game (`0x4062d0`); the port did not. Now it does (`frontier::new_homes`, `PastRules::homes_unmarked`).
  Til-Maul, which sat with 104 warships beside player 2's home for 141 turns, was shut in by this. Attacks set out by turn 122: 54.2 a game
  now, 55.7 in the original, 41.7 before.
* **Computers traded technologies only.** In the original their exchanges draw from planets and promises too, and most planets that change owner
  in peace go that way. They ask for planets where they have settled in the same system (the figure is in `presence.rs`, and is read from the
  original's saves). The port also weighed technologies far too high. Both are `PastRules::technologies_only_traded` before 115.
* **A second player changes no rule.** Two idle people shut in more computers than one, as their homes could not be attacked. That is gone too.

## For QA

* A new game is needed: the homes of games begun before this build stay as they were. With 8 computers, look whether empires at war with a player
  next door set out, and whether home stars see battles by turn 80 to 140.
* A planet that changes owner between two allied computers without a fight is a trade, not a fault. A computer may ask a player for a planet in an
  exchange, in a system where both have settled.

## Left

* Computers keep about a fifth fewer warships in task forces than the original's in these games (turn 80: 3.9 against 4.9 an empire;
  turn 122: 9.4 against 11.4), before the change too. The ships at home agree. Not looked into.
* What the handoffs above list under "Left" stands.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* A game loaded from one of the original's saves brings its sets of stars with it. What goes wrong as a new game is made never shows in a
  comparison that starts from such a save: play new games in both (`tests/attack_compare.rs`, `new_games`).
* A planet with a new owner is not always a conquest. The column `peaceful` of that tool counts those got from an empire not at war with the new
  owner.
* The original's saves keep every exchange with each item's worths and its weight in the draw (`gam::small::ExchangeItem`), so a rule about them
  can be checked exactly, without dice.
* The long game's empire numbers move at turn 67, so match owners by name before counting captures.
