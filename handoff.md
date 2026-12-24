# Handoff: lasting goodwill for given planets and technologies (row 9.65), 2026-12-24

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoffs before are
`git show 2a92012:handoff.md` (the SitRep after giving a planet away) and
the ones it names; their "Not done", "Next" and "Left" still stand, but for
the goodwill, which is done here.

## What this thread did

Plan and outcome: [`docs/plans/gift-goodwill.md`](docs/plans/gift-goodwill.md);
the rule is in `diplomacy.md`, "Lasting goodwill".

* A planet given away raises the taker's `BaseCore` towards the giver by its
  people per region plus its regions, less what is left of the last planet's
  (which wears off by 1 a turn). A technology raises it by 2 for each level
  the taker is short on its first requirement, or by 1.
* Gifts and accepted demands earn it; exchanges and counter-offers do not. It
  never fades; its readers count at most 60. No die is drawn.
* The import reads the two new figures from an original save.
* Games saved by earlier builds stop at their first turn, as the state's hash
  takes in the two figures.

## Left

* The amounts were read in the exe, not seen in a save: none of the original's
  saves at hand holds a planet gift.

## For the next QA

* On the KLACKON turn 200 save give Voross IV to the Devin in the original,
  keep its autosave of the turn the planet changes hands, and compare the Devin
  side's `+8` and `BaseCore` with the port's.
