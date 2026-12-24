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

## Outcome (2026-12-24)

| Question | Answer | Address |
|---|---|---|
| Which forces break up | every force on the planet whose empire is not the heir's, first listed first, each into its own empire's pool with a wait of 5 and a `GroundForceDisband` | `0x6a2c40`, `0x59d920` |
| Does the reason matter | no, only the heir the caller names. A gift names none (`0xff`), so the taker's own forces would go too | `0x69d840`, `0x69c8b0`, `0x69d5b0`, `0x6a27a0`, `0x6c6150` |
| A ground battle listed there | not touched; the next set-up drops an entry with no other empire's force | `0x59c270` |
| `0x5b3410` | not a report: lasting goodwill, `BaseCore` on the taker's view of the giver. The notes had read it as naming nobody (original-bugs row 59, corrected) | `0x5b5200`, `0x5b4b50` |

1. `GameState::leave` breaks the forces up for a gift, an exchange, a
   breakaway, a planet lost to no one and a destroyed one (which did it for
   itself before). A conquest does the same in `ground.rs`, where a third
   empire's forces used to stay.
2. The client's "X has been lost", "X is now ours" and "arrived at" lines are
   gone. The refused order and debt lines stay.

KLACKON turn 200, Voross IV given to the Devin, who have it with turn 202:

| | Before | After | Original |
|---|---|---|---|
| Disbands told | none | 10 Infantry Division 2, 23 Mobile Division 3, 45 Marine Division 3 | the same three, in this order |
| Forces left on Voross IV | those three | none | not seen |
| The giver's pool | 209 units, none waiting | 217 units, 8 of them waiting 3 more turns | not seen |

The wait is 3 rather than 5 because the pool counts down twice a turn
(original-bugs row 146). Nothing else in the giver's reports of either turn
changed. The golden hashes did not change.

Left: the goodwill is not in the port. `diplomacy.md`, "Handing one over",
says what is traced and what is not.
