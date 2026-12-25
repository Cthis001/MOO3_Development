# Plan: lost and new task forces in the FLEETS list (row 7.14)

QA (build f59d17b, KLACKON turn 200 played to 207) found two differences:

1. a task force destroyed in a battle stays in the list with 0 ships; the
   original's is gone;
2. new colony task forces are called "Task Force 257", "266", "267"; the
   original calls them all "15 Col Det".

Steps:

1. Read in the original where a lost task force goes and how a name is made
   (`ships-and-task-forces.md`, "Names and empty task forces").
2. Causes in the port: a battle empties the rings but nothing ends the task
   force, and one formed without a name is called after its id.
3. `GameState::clear_lost_task_forces` before the space battles and at the end
   of the empires' turns, as the original's sector slot 70; a test first.
4. `fleet::made_name` for every task force formed without a name.
5. All tests on Windows and Linux, two copies of a game compared every turn,
   then merge.

6. After the merge, QA's two rows on the turn-200 save: "15 Short Pack" showing
   where the original's list ends, and the two "10 I.F. Det" the other way
   round. The rows stand 37 apart, not 34, so 10 show, not 11; the list gets
   the original's sort, with its own counter, and the systems' order.

Names and the list are game state, so both rules use only that state and give
the same on every machine.
