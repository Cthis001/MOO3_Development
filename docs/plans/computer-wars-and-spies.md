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
* A failed war roll's `FailMods` are not ported.
* Space battles (row 8.1) are set aside.

## Steps

1. **Measure one turn.** A probe that plays each save of the long game one turn
   over many dice and sets the *change* of every diplomatic figure (relation,
   casus belli, lasting goodwill, core reactions, "means war", losses, border
   policy, agreements, stance) and of each spy office beside the original's
   change. A mean outside its own spread is a rule; one inside is dice.
2. **Measure the long run.** The same save played on over several seeds, against
   the original's saves of the same turns: relation, wars, peace, spies.
3. **Trace** each figure outside the spread in the exe, `FailMods` first.
4. **Fix**, a failing test first. A turn rule that changes gets a `PastRules`
   entry, the next `PROTOCOL` and a kept save.
5. **Check and record.** `driver.sh parity` (raise what improved), the original
   save tests, fmt, clippy, all tests; docs, plan row, handoff, pull request,
   merge on Windows and Linux green.
