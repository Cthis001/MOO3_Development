# Handoff: the diplomacy messages (row 8.4, 9.58), 2026-12-23

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoff before (the SHIP
TASK FORCE screen) is `git show 17d3fdc:handoff.md`: its "Left" and "For the
next QA" still stand, as do the older ones it names.

## What this thread did

Branch `claude/project-thread-xv55zo`. Plan:
[`docs/plans/8.4-diplomacy-messages.md`](docs/plans/8.4-diplomacy-messages.md);
write-ups: `docs/reverse-engineering/diplomacy.md` ("The ambassador's words",
"A trade offer from an empire at war", "Where a proposal goes"), `sitreps.md`
and `ui-layouts.md` ("Foreign office: diplomacy").

* The ambassador's words in View Incoming Messages, from the nine `Diplo*`
  sheets (`moo3-data` `diplo_words.rs`, client `ambassador.rs`).
* "You have pending Diplomacy messages." shows without its link's markup, for
  a proposal read too, and a click on it opens the DIPLOMACY tab.
* The in-box has nobody picked when the tab opens and after each turn, and
  shows the player's own proposals that came back answered.
* **A game rule changed:** a proposal read is a new message like any other. It
  costs the reader's reactions, applies the kind's modifiers and starts the
  reader's own wait again. An answer about trade no longer marks the reader.
  Traced, and seen in the original's saves.
* `Hud::foreign_office_open` was never true when the office was opened by its
  tab (it compared the frame with the screen in it), so the emphasis list did
  not close on a click elsewhere and the ambassador's theme did not play. It
  is fixed; listen for the theme.
* A text that is only a space (`SPACE`) keeps it when the strings are read.
* Three faults of the original recorded, bugs 115 to 117.

No code change was needed for the order of the in-box's boxes, the colour of
war, or trade offers at war: the port already did as the original. Tests hold
all three.

## Left

* The words use the original's tables and dice, but not its rolls, so the two
  games can word one message differently. Compare the sentences' build, not
  the wording.
* In the original only the word "Diplomacy" takes the SitRep's click; in the
  port the whole report does, and the word is not marked. Links to planets and
  other screens are not followed yet.
* `tests/original.rs`: nine tests fail with the install as it is, on main too.
  They expect the turn-1 game's autosaves, and `AutoSaveHistory` now holds a
  KLACKON game at turns 196 to 200.

## For the next QA

On the original's turn-2 save, end the turn and open the foreign office: which
empire's box holds a message can differ, since it depends on the random rolls.
Look at the header (blank), the two buttons (greyed) and the words of each
message.
