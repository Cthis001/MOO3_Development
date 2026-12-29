# Plan: does the computer play the player's empire as well as in the original over a whole game? (rows 7.8, 7.4)

QA played new games with auto-run to 300 (Human, Cluster Small, 1 computer player, Easy). Five games of the original
ended at turns 198 to 396 with production 28,213 to 130,879 for the player; one game of the port (build c0063779) ended
at 176 with 9,762. One game proves nothing.

## Steps

1. A measuring test that plays many such games without a window (`crates/moo3-sim/tests/whole_games.rs`): the
   client's set-up, other seeds, a line for every empire at turns 50, 100, 150, 200 and the end.
2. The same games in the original on cthis's PC, by script, with their autosaves kept; read with the same test.
3. Compare the spread of end turn, production, population, planets and treasury, turn by turn.
4. If the port falls behind: the turn and the figure it starts in, the cause in the original's code, the largest one
   fixed behind the next protocol (92), `driver.sh parity`. If it is chance: the figures here, and no rule changed.
5. Plan rows, handoff, one pull request.
