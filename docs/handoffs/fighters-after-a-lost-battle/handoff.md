# Handoff: enemy fighters in view after a lost battle (part of row 8.1), 2026-12-28

## What this thread did

[Plan and findings](../../plans/8.1-fighters-after-a-lost-battle.md). Notes only: no code, rule, protocol or save change.

* **QA saw no enemy fighters at Tania 43 and 44 seconds in, where three films of the original show two or three groups**
  (build 6c954e47, the enemy from the south-west of the screen). The port's three groups are alive and flying; two are past
  the picture's edges and the third leaves it as the clock shows 44.
* **It is chance.** With our fleet and planet gone, fighters fly to places at random in both games, by the same rule. From
  the last loss on they leave the picture as fast in the port as in recordings of the original.
* **QA's five samples are one battle**, the one this save always gives. Of 24 battles from that side 2 show no group at both
  seconds and 6 show two or more at both.

## Left

* Our fleet at Tania is gone 33.2 seconds in on average from that side, by the rules; the one recording of the original says
  34.1 and QA sees a gap of 1 to 2 seconds. Known since PR 751, not looked into here.

## Traps

* Another save of the same turn does not give another battle in the port. For other dice use the probe
  (`MOO3_RE/end84/probe.exe`, source `tac_probe.rs` beside it).
* QA's stills leave out the lowest quarter of the screen. `MOO3_RE/end84/after_qa.py` counts groups in that part only,
  `both_qa.py` sets the port beside the recordings by seconds from the last loss.
* Compare by seconds from the last loss, not by the countdown: the planet falls 36 to 45 seconds in.
