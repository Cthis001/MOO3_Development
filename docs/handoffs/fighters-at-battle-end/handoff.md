# Handoff: enemy fighters at the end of a lost battle (row 8.1), 2026-12-28

Status lives in [`docs/project-plan.md`](../../project-plan.md). What the root
[`handoff.md`](../../../handoff.md) and the handoffs it names list under "Left" still stands.

## What this thread did

[Plan](../../plans/8.1-fighters-over-a-planet.md). QA saw no enemy left on the screen at the end of a lost battle at
Tania, where the original shows small groups. Network protocol 79; saves of earlier builds keep the old rule
(`PastRules::planets_face_north`).

* **The groups are fighters**, not ships, and the port had them too: alive, seen and drawn, but outside the picture. In
  QA's battle none was in it from 36 seconds on.
* **A battle's planets face the way everyone starts out facing**, as read out of the running original. They faced +y,
  and fighters that had finished our fleet waited on the far side of the planet, just past the picture's edge. They now
  wait on the near side, as in the original.
* **What is left of it is chance.** With nobody left to fight, fighters fly to places at random in both games, so a
  battle can still end with an empty picture.

## Left

* Not looked at in a running window: worked out from the places in the film and in recordings of the original.
* QA copy B is recording more battles of the original from the south-west of the screen (the enemy in the east) to see
  whether our fleet's life there, 5 seconds shorter in the port, is real.
  The way planets face does not change it (33.0 seconds before, 32.9 now, 13 battles).
* From the north the port's enemy fighters are still some 2.5 seconds late.

## Traps

* QA's compass is the screen's: "from the south-west" is an enemy in the east (+x) of the map. The opening camera is
  turned by 120 degrees.
* `MOO3_RE/gone82` has the probe (`probe/tac_probe.rs`, put it in `crates/moo3-net/examples`; `LATE=1` prints where wings
  are late in a battle) and `fly.py`, which says when one is in the opening picture, for the port and the recordings.
* `MOO3_BATTLE_LAST=1` in `battle_compare` now means the rules until protocol 78.
