# Handoff: an attack offered on a planet just given away (rows 8.1, 9.65), 2027-01-01

Checked, no fault, no rule changed; protocol 170 is free. [Plan, outcome and figures](../../plans/gifted-planet-attack.md).

* With nothing signed between two empires, a giver whose ships stay at the planet may attack it, and the scheduler proposes Assault Planet
  when they own another planet at the star and are strong enough. By the original's code it does the same; QA's turn comes out alike by both rules.
* The rule on called-off battles in 1.3 (#879) has no part in it, nor has the network.
* New test: `battle::tests::a_giver_without_a_pact_may_attack_the_planet_given`.
* "Neither side engaged in battle" and "no fight took place" are texts of one report, drawn by chance. Don't reopen.

## For QA

* To avoid the attack: sign a pact before the gift, move the ships away, or pick Defend Planet in the scheduler.
* Before taking a difference for one of 1.3, compare the row's mission first: it goes by strength and by the giver's other planets there.

## Left

* cthis's choice whether 1.3 should not propose the attack on a planet just given away. It would be a rule of its own, with its own protocol.
* The replay's test is not in the repo: `gifted_attack_probe.patch`, in `MOO3_RE\gifted_attack_saves` on the Windows PC, with its output.
