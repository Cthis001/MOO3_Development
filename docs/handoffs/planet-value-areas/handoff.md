# Handoff: two planets whose ring is a step too far (rows 7.4, 7.14), 2026-12-31

## What this thread did

[Plan and figures](../../plans/planet-value-areas.md). Network protocol 150 (147 to 149 belong to PRs 878, 876 and 879).

* **The ring is the planet's value, not its infrastructure**, and infrastructure was right on every planet but one
  (Achird IV, by chance). Bleoberis II was
  worth 306 in the port and 297 in the original, Que II 100 and 97: both just over a step of 50.
* **The original never gives a planet the points for fully built economy areas.** It adds up an area's `Cost` with the routine for
  `+` and `-` entries, and every one is an `=` ([original bug 233](../../original-bugs.md), kept in both versions, not yet decided
  for 1.3). The port gave them. Turns already in the port's saves play by the old rule (`PastRules::full_areas_add_worth`).
* **Evidence:** after one turn from six of the original's saves (turns 60 to 249) 1,387 of 1,457 owned planets have the next save's
  value exactly, 664 before. None of the 756 with such points had it.
* **Checked:** all 247 older saves load, and every parity figure is at or above its floor (three floors raised).

## Left, as leads

* **The 70 planets still off** have nothing in common that shows: ten owners, all six saves, 43 too high and 27 too low. 30 are off by 3 or
  less. Only 12 are off by more than 20, one of them Achird IV, bombed that turn by other dice. Not looked at further.
* What [the thread on troop transports](../transports-all-or-none/handoff.md) and those before it list under "Left" stands.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* **A screen of one of the original's saves just loaded is not the screen after END TURN.** Tax Income is worked out anew on a load and
  differs by up to 1% ([why](../../plans/planet-tax-income.md)). Compare like with like, or read what the save says was collected.
* A planet's research and expenses go by the spending shares its viceroy drew that turn: compare many dice.
* `MOO3_RE/infra-two-planets`: `zz_worth.rs` sets every planet's value against the original's next save, by its four parts;
  `zz_side.rs` does it for what the ECONOMICS panel shows.
