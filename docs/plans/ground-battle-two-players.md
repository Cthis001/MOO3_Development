# A ground battle between two people (row 8.2)

QA played a network game on 2026-12-26 (sections 288 and 289 of copy B's report). The
defender's page said VICTORY, attacker 0 of 10, while the attacker was still at GROUND
COMBAT: PHASE 2 and had not pressed READY. The SitRep had a line for the space battle and
none for the ground battle.

## Found

* **The early result is the port's fault.** The original fights a ground battle only
  once both sides' orders are in (`0x59c6c0`), so no row has a result before. The port
  showed the turn as first played, with the computer's plans on both sides. The
  attacker's READY did count: the turn was played again with it, and the result could then change
  under the defender's eyes. The defender could also choose with that result in view.
* **The SitRep lacks a line.** The original's 291 SitRep rows have none for it, but the
  battle's end files one itself (`0x5978a0`), its text in the program: to the attacker
  and to the defender, however it ended. QA saw it in the original after a landing
  on Pinell IV. The table is in [`sitreps.md`](../reverse-engineering/sitreps.md).

## Steps

1. `moo3_net`: `BattleStep::CommitGround`, `BattleNews::GroundCommitted` and
   `GroundOver`; the host waits for every person in the battle, and takes no orders from one who
   has committed. A person done with the phase, or gone, holds nobody up.
2. `moo3_client`: a row has no result until the host says so, names of those who have
   committed go green, and READY becomes DONE while the window waits.
3. Protocol 52 (the messages only; no rule of the turn), `rules-52.moo3save`.
4. Tests: the host's table, the page, and two connected players with the original's rules
   (`a_ground_battle_waits_for_both_players`).
5. `moo3_sim::reports::ground` tells both sides, before a captured technology is told;
   `sitrep::ground_kinds` has the texts and the picture.
