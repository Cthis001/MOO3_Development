# Handoff: do we have fewer people under auto-run than in the original? (row 7.4), 2026-12-30

## What this thread did

[Plan and figures](../../plans/auto-run-people.md). No rule was changed, so the protocol stays 132 and 134 is free.

* **It is chance: the original's 13 Easy games had lucky starts.** Played on in the port from their own first turn, the player's empire has as many
  people as in the original (102 against 102 at turn 80). New galaxies give 84, which is what the thread before had compared.
* **Every single turn agrees**: over 1,545 turns, what grows, moves in, leaves, is settled and is lost comes out the same.
* **Easy gives the auto-run empire no bonus**, in new games and in loaded ones.
* **A fault in our measuring tools is corrected.** They gave the player's empire to the computer after a save had opened for a person. On turn 1 half of its
  first ships were then scrapped and it founded nothing for 25 turns. `GameState::from_original_auto_run` loads such a game right. The game itself was never affected.

## Left

* Computer empires still end a little short in planets when the original's turn 1 is played on (98 against 103 for all eight at turn 100, z 2.6), but not from turn 80
  (103 against 103), and no single turn shows it. The faulty start of the player's empire was not the cause.
* **A lead:** the computers' gross product after one turn is 0.08% lower in the port (z 5.1, 12,360 turns), and their people grow 0.2% less (z 2.7). It comes from
  single turns where one empire makes 3 to 10% more in the original than with any dice tried, such as `h1_5` turn 132 empire 2, `h3_3` turn 117 empire 6
  and `h1_5` turn 103 empire 6. Look at which planets make the difference there. This may be what leaves the computers short.
* What [the thread before](../vanished-besiegers/handoff.md) and those before it list under "Left" stands.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* Compare the original's games with *their own* first turn played on before looking for a rule. A dozen galaxies differ by a third in people.
* Load the original's auto-run games with `common::load_auto_run`. Figures for empire 1 in older `played_on` tables that start at turn 1 are wrong.
* `h3_1` from turn 111 and `h3_2` from turn 108 are another game's saves; the bankruptcy thread's `rank.py` did not leave them out.
* `MOO3_RE/people135` has the tables (`final/one.tsv`, `final/on1.tsv`, `on80.tsv`, `on100.tsv`) and scripts (`on1.py` for games played on, `flow.py` and `prod.py` for single turns).
