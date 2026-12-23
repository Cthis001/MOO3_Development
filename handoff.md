# Handoff: bombardment phase and ground force screen (row 8.2), 2026-12-23

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoff before (the
SitRep) is `git show d0218be:handoff.md`.

## What this thread did

Branch `claude/project-thread-7sa4e1`. Plan:
[`docs/plans/8.2-bombardment-phase.md`](docs/plans/8.2-bombardment-phase.md).
Findings: `ground-combat.md` "The bombardment phase", `ui-layouts.md`
"Bombardment phase and ORBITAL ATTACK" and "Ground force screen".

* **G1.** A won assault on a planet leads to the BOMBARDMENT PHASE page (AI
  Control, Control Combat, COMMIT, CEDE ALL, NEXT PHASE) and, for Control
  Combat, ORBITAL ATTACK with its five orders. Rules:
  `moo3_sim::bombardment`, order `Command::OrbitalAttack`,
  `TurnReport::attacks`. Client: `moo3_client::orbital`. Network games send
  the orders as battle orders.
* **G2.** GROUND FORCES / ASSEMBLY: a heading with its badge for each
  quality, a line a unit, scrolling, the force's name (kept on
  `GroundForce::name`), the unit's portrait, "Rule 1:" before the one line of
  a force that cannot be built, no troop pods line.
* **G3.** Nothing to do: the SitRep battle lines came with PR #487, which QA's
  build did not have.
* `--battle invade` no longer orders the landing beforehand.
* Save version 12, network protocol 14. Older saves still read, but one in
  which a person won an assault on a planet diverges there and is refused.
* Original bugs 106 to 108 are kept.

## Not done

* The computer's land-or-bombard step still runs every turn, not only after a
  won battle (row 9.60). The ground phase's scheduler page (row 9.61). The
  bombardment animation, bursts and sounds (row 9.16).
* The longest Rule 1 line loses its last letters under UNIT INVENTORY, as the
  condensed font draws wide (row 9.59).
* MILITARY INFO's Army Formations: a line's lower words overlap the upper
  ones, on main too. The original sets a bottom text (flag `0x100`) at the
  rect's height less its lines times the point size (`0x72d240`), so 12
  pixels under the top one here; the port leaves 7 or 8.
* A side panel landing or bombardment ordered before the turn still works,
  beside the new phase.
* Not compared with the original in play: what each press of ORBITAL ATTACK
  does to the same planet, and a finished row of the page.

## Checked

* fmt, clippy and the workspace tests pass without the install. (A newer
  clippy, 1.97, also objects to a loop in `moo3-data/tests/rules.rs`, which is
  not from this branch.) With the install every test passes but the same six
  of `moo3-sim/tests/original.rs` as on main (row 9.55).
* 120 turns with the install's rules end in the same state hash as main, and
  copies and four machines agree. Those games have no person in them.
* Both bombardment screens and the ground force screen were photographed
  with the install and read against QA's two pictures of the original.
