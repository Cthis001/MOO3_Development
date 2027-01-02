# Handoff: screens show only what the player has found in 1.3 (row 10.24), 2027-01-02

## What this thread did

[Plan](../../plans/show-only-found-1.3.md), with what counts as found. Screens only: no protocol number, no `PastRules` entry, no new kept
save. Each player's client asks for its own player, so a network game plays the same on every machine.

* **The star's panel** counts planets found and ships seen in 1.3. An empire the player has met keeps its line at a star not explored,
  with "Planets: ?, ?", for the map already names the star for it. One not met has no line there, and the ring stays white.
* **The star system screen**: rings and names go by planets found, and OTHER FORCES lists only ships seen. OTHER FORCES is not in the
  plan row: without it, what the panel hides was one click away.
* **Exchange Items** lists the other empire's planets only once found.
* **Send Colony Ship** and Send Outpost Ship stay lit for a planet whose holder is not known.
* The questions are answered in one place, `moo3_client::found`. A game of the original's shows everything as before.

## Found on the way

**An explored star hides no holder.** Exploring scans every planet of a star, and the scan always tells the holder of today, met or not. So at
a star explored the rings, Send Colony Ship, SURVEY and the Planets list say the same in both versions, and the third and fourth fix show
only if a planet is ever left unscanned (`an_explored_star_has_no_planet_unscanned`: none in 40 turns). What a player notices is the star's
panel, OTHER FORCES and Exchange Items. Hiding the colonies of empires not met yet would be a new rule, and SURVEY and the Planets list would
have to follow it. cthis is asked.

What colony ships do on finding a planet taken is in [ai.md](../../reverse-engineering/ai.md), "A planet that turns out to be taken".

## QA, in a new 1.3 game and the same in an Original game

Not yet seen in the game window with the original's files.

1. Meet an empire, then click a star the map names in its colour that you have not explored. 1.3: its name, "Planets: ?, ?" and a white
   ring. Original: its figures and a coloured ring.
2. Explore it. Both: figures, coloured ring.
3. Exchange Items with that empire, a demand. 1.3: only planets at stars you have explored. Original: all but the capital.
4. Add one of them, take it out again: it is back in the list.
5. At an explored star far from your colonies with foreign ships: the panel's "Ships:" and OTHER FORCES show only the fleets the map
   shows (1.3). Send a ship there: all show.
6. Two players over a network in 1.3: each sees their own, with no desync.

## Left, as leads

* The map's own star names go by every holder: a star not explored, held by an empire met and one not met, is grey, which tells of the second
  (`scene::star_side`). Not in the row.
* No Enemy Presence on the Planets list counts unseen fleets (`settling::others_at`), so its filter still gives them away. Not in the row.
* What the threads before this one list under "Left" stands.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* System ships have no mark of who saw them, as task forces do. `found::system_ships` works the scan out anew (`sight::of_empire`), only
  for a star that has foreign ones.
