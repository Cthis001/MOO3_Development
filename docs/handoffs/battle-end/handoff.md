# Handoff: how a space battle ends (row 8.1), 2026-12-28

Status lives in [`docs/project-plan.md`](../../project-plan.md).

## What this thread did

[Plan](../../plans/8.1-battle-end.md). Rules: "The ten seconds after" in
[`combat-and-columns.md`](../../reverse-engineering/combat-and-columns.md). Network protocol 77; saves of earlier
builds keep the old rule (`PastRules::battles_stop_when_decided`).

* **A battle goes on for ten seconds once it is decided** or out of time, and ships fly and fire meanwhile.
  VICTORY, DEFEAT or DRAW comes after five of them. The port stopped at once and showed the word at once.
* **Out of time takes the win away**, also from a side that won less than ten seconds before (bug 207).
* **A battle in which nobody can do harm** still closes at once, now without a word, as in the original.
* **Fighter Status** says Fueling from a launch until the original's look every 90 seconds, however many
  fighters are out or lost. QA's box turned at 18 seconds as the last fighter was lost.

## Left

* A lost fleet's outline stays 2 to 4 seconds in the original. The port's was not compared.
* The original's 90 second look waits for a moment that chance decides; the port's is always at 92.5 seconds.
* At Tania the port's planet has no fighter left after about 12 seconds; in the one battle of the original that was
  read they were out until 35. The box no longer shows it, but the fight itself was not looked into.
* Not looked at in a running window: checked by tests and against recordings of the original.

## Traps

* A battle's length is now ten seconds more than the time it was decided. To compare with a figure from an
  older note, use `Film::decided`, not `Film::length`.
* `MOO3_BATTLE_LAST=1` in `battle_compare` now means the rules until protocol 76.
