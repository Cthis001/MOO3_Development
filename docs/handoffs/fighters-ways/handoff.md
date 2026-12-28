# Handoff: enemy fighters arrive when the original's do (row 8.1), 2026-12-27

Status lives in [`docs/project-plan.md`](../../project-plan.md).

## What this thread did

[Plan and measurements](../../plans/8.1-fighters-ways.md). Network protocol 72; the old flight stays for
saved games (`PastRules::fighters_fly_straight`). How the original does it: "The ways fighters fly" in
[`combat-and-columns.md`](../../reverse-engineering/combat-and-columns.md).

* In a battle somebody watches or leads, fighters have a place of their own, go round planets, and a side
  the computer leads turns them to the nearest enemy it sees every second or two. So the enemy's make for the
  planet until they see the fleet, as in the original.
* At Tania they come over the fleet up to 10 seconds later than they did, by the side the enemy starts on,
  within about 1 to 2.5 seconds of 15 battles recorded from the original.
* The enemy's losses at Tania stay the same (7.2 of 180 ships on average, 7.1 before). Ceded battles do not
  change at all.
* The battle screen draws fighters where they really are.

## Left

* From the north the port's come some 2.5 seconds later than the original's (three battles recorded); not
  traced.
* In battles nobody watches the original's computer turns its fighters to the nearest enemy too, every 3
  seconds; the port's keep to one target there.
* The original showed more beams at once: done since, see
  [as many beams as the original's](../beams-shown/handoff.md).
* Ships do not close up after losses.
* What [players learn when they lose touch](../lost-touch/handoff.md) and the handoffs it names
  list under "Left" still stands.
