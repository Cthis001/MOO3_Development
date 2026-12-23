# Handoff

What the last thread did and what the next one needs. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md).
The handoffs before are `git show 6dbbf4b:handoff.md` (SHIP TASK FORCE
finished, the star panel) and `git show 765adaf:handoff.md` (the diplomacy
messages): their "Left" and "For the next QA" still stand, and so do the
older ones they name.

## What this thread did

Screen gaps found by QA round 15 (plan row 7.14), on branch
`claude/project-thread-fnu0op`. Plan:
[`docs/plans/qa15-screens.md`](docs/plans/qa15-screens.md); write-ups:
`docs/reverse-engineering/ui-layouts.md`, the sections marked "(QA round 15)".

* **Empire > Policies:** the Oppressometer's and Labor's low and high lines,
  and the government's own description.
* **Personnel > Espionage:** only empires holding an agent are listed; the
  first spy is picked, with its picture; the stray blue square (a scroll
  thumb of no length) is gone from every screen.
* **Planets > Information:** the original's own order, the people's species,
  race and share, the money line, Shipyard Capacity.
* **Shipyards > SHIP DESIGN:** SELECTED ITEM INFORMATION, and the free space
  on the capacity bar.
* **Shipyards > FLEETS:** short names, OBSOLETE read from an original save,
  the picked line light blue, and the six ship buttons. They give the new
  order `Command::ScrapShips`; the turn scraps marked ships and pays for them
  as the original does. Both lists scroll. Network protocol 16, save version
  14. **An older port save of a game begun from an original `.gam` may not
  load** ("another build or other rules"): the import now reads the obsolete
  marks, and a save is replayed turn by turn. Load the `.gam` again instead.

## Left

* The Planets screen's sorts other than its own order were not traced again.
* With no spy, the original shows 0 for the figures and greys AGENT INSERTION
  and the retire button; the port leaves them blank and lit.
* SELECTED ITEM INFORMATION is blank while a list of parts to add is open.
* Scrap marks in an original save made in mid-turn are not read.
* A marked ship that a later order puts in a task force still shows as
  "SCRAP" until the turn, which leaves it alone.
* `discovery::tests::a_probe_finds_the_host` and the FFmpeg movie test have
  time limits and can fail on a busy PC.

## For the next QA

On the turn-200 KLACKON save:

* **Achird I's money** reads 18078 AU in the port; QA saw 10410 AU in the
  original, three turns later. The words match; the amount was not checked.
* **Scrap ships in both games:** mark a reserve ship and a system ship, end
  the turn, and compare the money each pays.
