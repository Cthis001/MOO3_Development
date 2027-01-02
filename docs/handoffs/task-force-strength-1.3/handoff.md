# Handoff: how much of a task force is left, in 1.3 (row 10.41, part 2), 2027-01-02

## What this thread did

[Plan](../../plans/task-force-screen-1.3.md), part 2. Network protocol 177, no `PastRules` entry, save version 24 as before. Bug 165: on the
planet screen's MILITARY INFO, SPACE, a task force's second word tells how much of it is left. In the original it is always Full Strength.

* A game of 1.3 keeps how many ships each task force was formed with (`TaskForce::formed_with`). Only the turn sets it, no rule reads it
  and the hash leaves it out, so every 1.3 save of before plays to the hashes it has.
* A game of the original's has none of it: its stored states are as before.
* The words (`planet_screen::military::strength`), by the ships left: more than 90% Full Strength, 80% Combat Ready, 70% Fit for Duty, 60%
  Questionable, 40% Unfit for Duty, 20% Depleted, else Cadre.

## Choices made

* 60% for Questionable. The original's 55 can never come up; it may have been meant as 6 tenths or as 55%.
* Only lost ships count, as in the original, not damaged ones.
* A task force already worn down when an older 1.3 save is opened counts as whole from there on.

## Checked

Tests: the number is the same on a machine that comes back from a stored state every turn, stays when a ship is lost, and never is in a game
of the original's; every step's word. The screen itself was not seen: that needs the original's files.

## QA, in a new 1.3 game and the same in an Original game

1. Form a task force of ten ships or so. Before END TURN and after it, MILITARY INFO (SPACE) of a planet at its star says Full Strength.
2. Lose some in a battle and keep the rest: in 1.3 the word goes down by the shares above (7 of 10 left: Questionable). Original: still Full Strength.
3. Save, load: the same word. Two players over a network: both see the same word for the same task force, and no desync.
4. Load a 1.3 save of an older build: it opens as fast as before, and its task forces say Full Strength.

## Left, as leads

* What [part 1](../task-force-screen-1.3/handoff.md) lists under "Left", but for this.

## Traps

* A new field of the state that the hash leaves out has to be set inside the turn alone, or two machines could differ unnoticed.
