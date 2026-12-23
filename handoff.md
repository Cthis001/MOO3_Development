# Handoff: the Victory screen (row 8.6), 2026-12-23

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoff before (the
diplomacy messages) is `git show 765adaf:handoff.md`: its "Left" and "For the
next QA" still stand, as do the older ones it names.

## What this thread did

Plan: [`docs/plans/8.6-victory-screen.md`](docs/plans/8.6-victory-screen.md);
write-up: `docs/reverse-engineering/ui-layouts.md`, "The Victory screen's
figures" and "Victory screen's HISTORY list".

* OVERVIEW opens on the first empire of its list, the New Orions once met.
  Its figures, the unrest mean, the ship counts, the allies and enemies and
  the relation lines follow the original's rules. The empire and Rules of
  Engagement boxes are drop-downs that open a list.
* A person can set the Rules of Engagement (`Command::SetBorderPolicy`). The
  sim already kept, hashed, imported and read the policy (computer players'
  ground units, battle retreats and missions, war losses, spies); no reader
  is missing.
* HISTORY lists the power graph's empires in order of appearance, those lost
  since too, and shows race names.
* STATUS counts the New Orions, shows the last Senate share, the score and
  the place, and one line an expedition. The X's tell only the player's part.
* DEPLOY uses the computer players' builder. A second DEPLOY in one turn no
  longer picks the ships of the first.
* The Senate keeps the last count's shares (`Senate::shares`, read from a
  save). They are not hashed, since no rule reads them; no golden hash moved.
* Bugs 118 and 119 recorded.

## Left

* The original's picture of HISTORY has no line for Kinokovi, though it is
  ticked. No rule found leaves it out; the port draws it.
* Whether the original's ship counts include task forces in flight is not
  settled. The port counts them.
* The Senate's and the X's headings go grey when that victory is off: not
  ported. "Graph Empire History By" still steps on a click instead of opening
  a list, and the graph's scroll bars do not work. Forced labour always shows
  Allowed (not in the sim).
* `tests/original.rs`: nine tests fail with the install as it is, on main too.
  They expect the turn-1 game's autosaves, and `AutoSaveHistory` now holds a
  KLACKON game at turns 196 to 200.

## For the next QA

Open HISTORY in the original on the KLACKON save, untick and tick Kinokovi,
and see whether its line comes. Then compare OVERVIEW for an empire in debt
and one with several enemies.
