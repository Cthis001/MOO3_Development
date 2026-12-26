# Plan: the computer opponents' wars and spies (row 7.4)

**Goal:** find where the port's computer empires declare war, make peace and use
spies differently from the original's long game, trace the causes, and fix those
that are rules. Differences that are only dice are shown to be dice and written
down, not changed.

**Known before starting**

* From one turn the choices match: wars 0.0134 against 0.0123 a peaceful pair a
  turn, offers 0.102 against 0.098 ([offer rate](computer-offer-rate.md)), and
  what becomes of spies matches too ([tech theft](tech-theft.md)).
* Over many turns they do not: wars run high, and the average relation at turn 60
  is 12.8 in the port, -0.6 in the original. So something small is off every
  turn, or something that single-turn counts do not look at.
* The long game: 1 war at turns 30 to 40, 3 at 50 to 70, 5 by 90; 1 to 5 spies an
  empire by turn 100.
* A failed war roll's `FailMods` are not ported (`re-audit-unresolvable.md`, U-25).
* Space battles (row 8.1) are set aside.

## Steps

1. **Measure one turn.** A probe that plays each save of the long game one turn
   over many dice and sets the *change* of every diplomatic figure (relation,
   casus belli, lasting goodwill, core reactions, "means war", losses, border
   policy, agreements, stance) and of each spy office beside the original's
   change. A mean outside its own spread is a rule; one inside is dice.
2. **Measure the long run.** The same save played on over several seeds, against
   the original's saves of the same turns: relation, wars, peace, spies.
3. **Trace** each figure outside the spread in the exe. (Not `FailMods`: cthis
   decided on 2026-12-22 to leave them, and the relation one turn on shows no
   lean that they would explain.)
4. **Fix**, a failing test first. A turn rule that changes gets a `PastRules`
   entry, the next `PROTOCOL` and a kept save.
5. **Check and record.** `driver.sh parity` (raise what improved), the original
   save tests, fmt, clippy, all tests; docs, plan row, handoff, pull request,
   merge on Windows and Linux green.

## Result (2026-12-26)

Measured with `crates/moo3-sim/tests/war_spy_compare.rs` (its header says how to
run it) on the long game: 69 turns played once over 24 dice, and turns 30 to 100
played through over 10 dice. Five differences were rules, and are fixed
(protocol 46, `PastRules::before_seen_stances`):

| What the port did | Original | Measured |
|---|---|---|
| Loading one of the original's saves, took every computer's military to have noticed today's stance | The save has the stance it last saw; a war or peace made that turn starts the border policy over ([`save-import.md`](../design/save-import.md)) | Border policy under a treaty, z 8.0 before, 0.0 after |
| Kept a floor of 0.2 of the average in the border policy's draw | Clears it to 0 (`0x637970`) ([`ai.md`](../reverse-engineering/ai.md)) | A war-like front without a war relaxed 7 times in 320, never in the port |
| Gave `Increase Sanctions to Embargo` its own modifiers | Rolls `Impose Embargo`'s ([`diplomacy.md`](../reverse-engineering/diplomacy.md)) | -70 on each reaction, not -30 |
| Let the New Orions, and senate members asked by an isolated empire, answer every proposal | Only peace offers (`0x5b78d0`) | 27 trade offers, none answered; the port took most. Messages with the New Orions 0.048 a turn, port 0.090 before, 0.052 after |
| Weighed the risk of spying on a new contact a turn late | At once, for the higher empire of the two ([`spies.md`](../reverse-engineering/spies.md)) | RISKROW |

**Dice.** From one turn to the next, wars begun and ended, offers, treaties, trade,
relation, casus belli, and the spies' number, training and prison are all within
chance of the original's. Played through (original, then the port's mean and
the spread of its games):

LONGTABLE

One long game is one throw, and every row of it follows from the one before, so
a row at two spreads is no proof of a rule. LEFTOVER
