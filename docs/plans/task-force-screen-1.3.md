# Plan: the SHIP TASK FORCE screen and the military list in 1.3 (row 10.41)

cthis chose it for 1.3 on 2026-12-31: [original-bugs.md](../original-bugs.md) rows 111 to 114, 119 and 165. A game of the original's keeps
all six. It comes in two parts, because only the last one touches the game's state.

## Part 1: the screen (the client only, no protocol number)

1. **A failed AUTO-BUILD** (111) shows the empty rings, the full list and why it failed; ACCEPT, CLEAR ALL SHIPS and the remove button go grey.
2. **CLEAR ALL SHIPS** (112) works the rules out again, and the army stays in sight, as it still goes aboard.
3. **The mission picked for an army counts** (113). Transport takes the army aboard. Any other makes a task force of that mission, with its
   rules and name, and the army stays behind in the pool: its picture goes, and comes back with Transport. The rules allow an army on a
   transport only (`fleet::form_chosen`), so the other way would have been to grey seven of the eight missions, and then none could be picked.
4. **A dragged ship goes to the slot it is dropped on** (114), in another ring or its own, if that is empty or has its design. On a slot of
   another design it goes where ADD would put it, or stays if it is that ring's already. The rules are worked out after it.
5. **Ships of one speed keep the empire's order** (119), as in the original's own network games. A ship taken out of the rings goes back to
   its place, not to the end.

Nothing here touches a rule, order, message, save or hash: ACCEPT sends the order it always did, and the turn checks it as before. All ask
`GameState::edition` (`task_force_window::corrected`).

## Part 2: how much of a task force is left (165; protocol 177)

The planet screen's list compares a task force's ships with the number it was formed with, which nothing in the state tells: a lost ship
drops its link to its task force. So a 1.3 game keeps that number, `TaskForce::formed_with`.

* **Only the turn sets it** (`Fleets::note_formed`): after the orders and after each phase it notes every task force that has none yet. No
  screen does, so it is the same on every machine. Until then, in the turn a task force is formed, it reads Full Strength.
* **The hash leaves it out.** No rule reads it, and in the hash it would stop every 1.3 save there is. So there is no `PastRules` entry.
* **A game of the original's** never has one, and a state stores the field only when it is there: its stored states are byte for byte as before.
* **Older 1.3 saves:** their stored state opens as it is, and a task force that had lost ships by then counts as whole from there on.
* **A protocol number all the same:** an older build cannot read the new stored state.
* **The steps** are the original's, in tenths of the number: more than 9, 8, 7, 6, 4 and 2. The fourth is 55 there, which nothing reaches; 6
  is our choice, in line with the three above it. 5.5 would be the other reading.

## Steps

1. Tests with a made-up game, in both versions, for each of the five. The older tests of this screen need the original's files.
2. `task_force_window.rs`.
3. Format, Clippy, all tests. The pictures need the original's files, which the cloud does not have: looking at them is left to QA.
4. Plan row, bug rows, ui-layouts.md, handoff. Then part 2.
