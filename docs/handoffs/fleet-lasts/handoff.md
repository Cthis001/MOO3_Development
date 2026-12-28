# Handoff: a fleet at Tania lasts as long as in the original (row 8.1), 2026-12-28

Status lives in [`docs/project-plan.md`](../../project-plan.md). What the root
[`handoff.md`](../../../handoff.md) and the handoffs it names list under "Left" still stands, apart from
"our fleet is gone 5 to 15 seconds sooner", which is done here.

## What this thread did

[Plan and measurements](../../plans/8.1-fleet-lasts.md). Network protocol 73; the old rules stay for saved
games (`PastRules::hides_behind_any_planet`, `PastRules::before_reaches`).

* Enemy carriers hide behind their own ships, not behind our planet.
* A gun waits until the enemy is within its own reach, and fires as often as its mount and
  modifications say, not its `WeaponsTable` row.
* Those with missiles or fighters to send turn to fighters and missiles at any distance.
* An enemy can be out of sight from the first moment. The original's first look comes at once, not
  after 10 seconds: read out of the running game.

At Tania our fleet lasts 22 seconds from the east (original 23, 17 before) and 31 from the north (31, 26
before). The enemy loses 3.6 of 180 ships on average (original about 4, 8.7 before).

## Good to know

* The earlier "about 7 ships lost at Tania" was the port's own figure. The original with our fleet
  led by hand lost 0, 0, 0, 0, 0, 0, 1, 10, 14 and at least 12.
* With the computer leading our fleet nothing changed (14.7 lost, original 13).
* `battle_compare` with `MOO3_BATTLE_LAST=1` plays by the rules until protocol 72.
* Scratch outside the repository: `MOO3_RE/near81` (`seen.py` reads who is in sight out of the
  running original, `side.py` compares seconds and shots by the side the enemy starts on,
  `endloss.py` counts losses in the recordings, `probe/tac_probe.rs` is the port's probe). `orig.py`
  there needs a fresh copy of the install in `near81/orig`.

## Left

* From the +x +y corner the fleet lasts 31 seconds, the original's 36, but that is one battle.
* Our fleet shows some 10 to 30% fewer shots at fighters than the original's. Not traced.
* Atria under Assault Planet is still always won, but we now lose 2 to 5 of 23 ships in 5 of 12
  battles, none before. Nobody has recorded the original there.
* (Ships closing up after losses is done: [ships close up](../ships-close-up/handoff.md).) From the north the enemy's fighters are some 2.5 seconds
  late, as before.
