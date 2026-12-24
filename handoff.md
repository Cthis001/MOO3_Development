# Handoff: Ship Design's item panels (8.7), 2026-12-24

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoffs before:
`git show f0c4a69:handoff.md` (new games' seeds, autosaves), which names the ones
before it, `git show f0f155c:handoff.md` (the galaxy map's drawing),
`git show a49804a:handoff.md` (drop-down lists, row 7.14, with what they do not
match yet) and `git show 7375793:handoff.md` (section 9 discovery, with its
probes and leads); both name older ones.

## What this thread did

Branch `claude/project-thread-oj65g1`, on main at PR 523. Plan:
[`docs/plans/8.7-ship-design-panels.md`](docs/plans/8.7-ship-design-panels.md);
trace: [`ui-layouts.md`](docs/reverse-engineering/ui-layouts.md), "Ship Design:
the item panels (8.7)".

* WEAPONS (DIRECT FIRE, MISSILES, FIGHTERS), ENGINES, DEFENSE and SPECIALS open
  the original's panels, with their lists, modifications, counts, speed box,
  figures, CANCEL and CONFIRM (`moo3_client::design_panels`,
  `designer::add_by_hand`). The plain lists of parts are gone.
* A new size, class or mission changes the design in place
  (`main_screen::set_design_box`, called by the boxes' lists), and the lines over the parts lag behind as
  the original's do. CONFIRM DESIGN is greyed while the design may not be built.
* NEW DESIGN keeps the last design's own name. Missions read in words, Focus
  Detection Array has its name, and Life Support, Crew Quarters and Bridge are
  in the original's order.
* AUTO-BUILD numbers its name as the original on a loaded original save
  (`StrCruLR466`): the save keeps the places of deleted designs, the port packs
  them, and `designer::design_count` reads the count from the names.
* Five more bugs of the original, all kept: `original-bugs.md` 137 to 141.
* On the KLACKON turn 200 save every figure is the original's: Laser Cannon,
  Nuclear Warhead, Fighter Laser Cannon and Thrusters' top speed.

## What is next

* The other rows left in 8.7: the Stealth box, MARK OBSOLETE with Shift.

## Left out

* The DISCARD CHANGES? question and the DESIGN CONFIRMED stripe.
* An arrow held down does not go on counting (0.04 s a step in the original),
  and the wheel only scrolls an open list, not the SPECIALS panel's.
* Computer empires of a loaded original save number new designs from the packed
  list. Keeping the places would change the state's hash.
* No code was found that greys CONFIRM DESIGN on an overfull hull; the port
  does what the QA pictures show.
* Nobody has listened to the panels' sounds.
