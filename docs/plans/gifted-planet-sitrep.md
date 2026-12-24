# Plan: the SitRep after giving away a planet (rows 8.8, 9.65)

Source: QA copy B, round 22 (2026-12-24, section 103), port 5684954, KLACKON
turn 200: Voross IV given to the Devin empire. It changes hands with turn 202
in both games; the reports of that turn differ.

## Gaps

| # | Original | Port |
|---|---|---|
| 1 | no line about the planet | "Voross IV has been lost", red, no icon |
| 2 | "Ground Force 10 Infantry Division has been disbanded and is returning to your reserves. Its 2 unit(s) will be held in the delay box for up to 5 turns.", and two more (23 Mobile, 3 units; 45 Marine, 3 units) | none |
| 3 | no line | "15 Trans Armad arrived at Pinell", green, no icon |

## What is known

* 1 and 3 are the client's own lines (`sitrep::changes`), made by comparing
  the state before and after. `sitreps.md` already lists them as having no
  row in the original.
* 2: `GameState::leave` (`breakaway.rs`, the original's `0x6a2c40`) clears the
  owner and queues but never touches `Planet::troops`. The giver's forces
  therefore stay on the taker's planet. `destroy.rs` already breaks the
  forces up at its own call of `0x6a2c40`.

## To trace in the exe before changing anything

* `0x6a2c40`: which forces it breaks up (all, the owner's, all but the
  heir's), in what order, and whether that depends on the reason. It is
  reached by gifts and exchanges (`0x69d840`), breakaways, a planet whose
  people died out, conquest (`0x69c8b0`) and destruction.
* What happens to a ground battle listed at the planet.
* `0x5b3410`, "a report" when a planet item is handed over: what it posts, to
  whom, and why QA saw nothing of it.

## Steps

1. Trace the above; note it in `ground-combat.md` or `breakaway.md`.
2. Failing tests: a planet given away with forces on it leaves none of the
   giver's there, its units are in the pool with their wait, and each force
   has its `GroundForceDisband`; the same for the other ways out, as traced.
   In the client: no line for a planet lost or won, or a task force arrived.
3. Fix: the forces break up in the shared step; the client's three lines go
   ("X is now ours" is the same comparison seen by the taker). The refused
   order and debt lines are outside this task and stay.
4. Check on the KLACKON turn 200 save: give Voross IV to Devin, two turns,
   and compare the lines, the pool and the planet's forces with the table.
   Run the original-save tests, as a sim rule changed.
5. Notes, plan rows, `handoff.md`, PR, merge once Windows and Linux pass.
