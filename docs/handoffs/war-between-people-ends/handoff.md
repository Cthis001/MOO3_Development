# Handoff: a war between two people that ended by itself (row 7.4), 2026-12-31

Checked, no fault, no rule changed. In QA's network game GAME1686 two wars between people ended with nobody asking for it.

## What came out

* Both lapsed by the original's rule for wars without battles, which asks nobody's leave and treats people and computers
  alike. Figures, and what is read and what inferred: [plan](../../plans/7.4-war-between-people-ends.md).
* It is not in `original-bugs.md`: `BaseRelations.txt` names the rule (`PreLapse`, `PostLapse`) and there is a report for it.

## For the next thread

* A network save replays only from the client's own start: `StartGame::new_game` with the client's `game_config`.
  `moo3-headless --load` leaves out difficulty, specials and events, so it says "another build or other rules".
* Play the turns in one pass, trying the rules that fitted the last turn first: 30 turns take 3 seconds.

## Left

* Whether wars between people should last until they make peace in 1.3 is a choice for cthis, not a fault.
