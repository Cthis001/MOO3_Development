# Handoff: space battle strengths and battle list (QA 8.1), 2026-12-22

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoff before (Pay
Tribute, row 8.4) is `git show e6fbc93:handoff.md`; its open points and
gotchas still stand.

## What this thread did

On QA's turn-200 KLACKON save the original's scheduler has one battle after
the turn: Pinell, 11 against 19, Assault Planet. The port had 11 against 180.
It now has the same row, with the save's own seed and with 96 others. One
commit per cause:

1. **The strength** counts the assaulted planet and its orbital ships
   (`0x471710`; `Scheduled::strength`). Pinell's 19 is 18 ships and the planet.
2. **What a computer player sees.** Its military reckons only with foreign
   task forces its scan reaches, 140 along the lanes it knows, plus its
   planets' scanners (`moo3_sim::sight`). The port counted every one on its
   way. The rule is checked against the masks in 72 saves (`ai.md`,
   "Defending colonies").
3. **Loading an original save** lists every task force again, so computer
   empires reconsider all their fleets that turn (original bug 104;
   `Fleets::relist`). It happens only when a save is opened to play
   (`start_state_from` in the client). cthis decided (2026-12-22): only for
   the original's saves; the port's own carry on as saved.

QA's rows of Pinell 1 against 180 and Amoont 11 against 45 came from
`--battle space`, which moves two of the player's task forces. Compare with
the original without it.

## Not done

* From the scheduler's thread (pull request 481, `git show
  fef35df:handoff.md`): the battle view is that plan's second pull request
  (`docs/plans/8.1-combat-screens.md`); SYSTEM VIEW for the selected battle and
  the bombardment and ground versions of the scheduler are not ported.
* The result at Pinell is one ship off. QA's notes on the original (row 8.1,
  turn-200 capture, entered with Control Combat) have the finished row as
  DEFEAT, KLACKON 0/11 and the enemy 19/19. When the port fights the battle
  itself it is the same defeat, the enemy losing none, but 10 are lost and 1
  gets away. How the original counts a ship that got away, or the battle's
  rolls, may explain it; neither is checked.
* 14 of 744 task forces on a lane to an empire's star are seen by the port and
  not by the original. Lane knowledge is the likely reason: the port asks for
  one end explored, the original has a second test (`0x6dcda0`) not matched.
* The port does not know which planet an orbital ship is at, so an assaulted
  planet counts all its owner has at the star.
* A save slot between 1 and 15 with no player loads as a person's empire
  (Variaiale in QA's save), so nobody gives it orders.

## Gotchas

* `Scheduled::strength` is per empire, in the order of `sides`; `strength_of`
  is a side's sum. Finished rows show it less the ships lost, so Pinell's enemy
  reads 19 / 19 as in the original. `ships` stays the plain count.
* Do not relist in `GameState::from_original`: the autosave comparisons use it,
  and their saves were never reloaded. Turns 196 to 199 get much worse with it.
