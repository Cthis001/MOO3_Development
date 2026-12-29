# Handoff: which planet of a system the computers bomb (row 9.99), 2026-12-29

## What this thread did

[Plan and figures](../../plans/bombing-order.md). The order computers bomb a system's planets in is a rule of the original's,
not chance: the same turn, star, empires and figures always give the same planet. The port had the rule and its dice right, but
three of the figures it draws by wrong. Found in the original's code and checked against its saves:

* **Orbital ships guard only their own planet.** The port had them guard every planet of the system.
* **A planet is worth what its last turn left it**, which the original's saves hold (`+0x168`). The port worked it out as the
  battle started, after people had grown and moved. Now kept in `Standing::worth`.
* **Large weights run over** (original bug 221, kept): the draw squares them in 32 bits.

At Achird the port now bombs the planet the original bombed in 109 turns of 109, 52 before; in the long game 70 stars and turns of
104 match, 68 before, none lost. Protocol 101, `rules-101.moo3save`; earlier games keep the old rule
(`PastRules::stations_guard_all`).

## For QA

From `qaB70_empty_planet_t221.gam`, only END TURN: Achird I falls on turn 222, then mostly IV, III, and later II and VI, in both games.

## Left

* **Other uses of the same figures**, not changed or checked: the New Orions' strike and the garrisons still work a planet's worth
  out as the game stands, and `planet_defences` leaves the orbital ships out where the original adds them (planet slot `0xf4`).
* Urna I in those saves belongs to an empire but stays struck on the original's every turn; in the port the count runs down.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* To compare targets, play one turn from each of the original's saves and look at which planets are struck, not whole games: one
  other choice early changes every later one.
* `MOO3_RE/bomb101`: `zz_bomb.rs` does that (`run.sh OUT DIRS [STAR]`, `sum.sh OUT`).
