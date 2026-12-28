# Handoff: a planet's own fighters in a space battle (row 8.1), 2026-12-28

Status lives in [`docs/project-plan.md`](../../project-plan.md).

## What this thread did

[Plan](../../plans/8.1-planet-fighters.md). Rules: "Detection" and "Battle setup" in
[`combat-and-columns.md`](../../reverse-engineering/combat-and-columns.md). Network protocol 78; saves of earlier
builds keep the old rules (`PastRules::moons_keep_no_lookout`).

* **How long a planet's fighters last was no fault.** Once launched they last as long as the original's from each
  side the enemy can come from: 13 to 16 seconds from the east, west, north and south, 20 to 24 from a corner. The
  "12 against 35 seconds" set an eastern start beside a corner start whose fighters had left late.
* **When they leave was.** With the enemy in a far corner the port's base often saw nobody at first and waited for
  its next look 10 seconds later. In the original the planet's moons keep a lookout too. Now they do.
* **Moons stand by their own slot.** The second and later moons stood too near: Tania's second at 9360, not 14040.
* **Missiles and fighters look for each other** as well as for ships.

## Left

* From the north the port's enemy fighters are still some 2.5 seconds late (not looked at here).
* Few recordings of the original start in a corner (12 battles), so how often its base launches late there is known
  roughly: 2 of 12, against 19 of 49 dice in the port.
* A missile in flight still has no place of its own in the port. How far it is from another launch is taken as what is
  left of its way and on from its target.
* Not looked at in a running window: checked by tests and against recordings of the original.

## Traps

* Compare fighters by the side the enemy starts from. A mean over all of them says nothing.
* A lost wing stays in the original's scene list for about 2.7 seconds, so an end read there is that much late.
* `MOO3_BATTLE_LAST=1` in `battle_compare` now means the rules until protocol 77.
* `Planet::moon_slots` changed the saved state, so an older late save loads once by playing its turns again.
