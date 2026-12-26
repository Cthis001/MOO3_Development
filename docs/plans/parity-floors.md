# Parity that guards itself (row 7.4)

The probes that set the port against the original's own saves print counts,
and nothing fails when a count drops. This makes them fail.

## Steps

1. Run `moo3-sim/tests/original.rs` and `every_section_reads_exactly` on main
   against each set of saves on cthis's PC (the turn-200 save alone, turns 196
   to 198, early turns, the LAN game, the long game). Fix what is only a
   test's own assumption; a rule that is off is reported, not fixed here.
2. Take the measuring out of the printing in `autosave_compare` (empire
   figures, planets' unrest, planets' money, trade sizes), `battle_compare`
   and `landing_compare`, so one piece of code counts for both.
3. A test plays each save one turn over several dice, adds the counts up and
   sets them against floors kept in one file. How far a count moves with the
   dice is measured, and the floor is that far under it; a count that no dice
   move has its floor at the count itself.
4. No saves, as on GitHub: the test says so and passes. The original's saves
   stay out of the repository.
5. Take the floors from main. Set them against the counts the documents
   record, and list what has dropped.
6. Break a rule on purpose, see the test fail, and undo it.
7. One short page: how to run it, how to raise a floor.
8. Plan row, handoff, PR, merge once Windows and Linux pass; delete the
   build output.

Battles (row 8.1) are set aside: their floors are the probes' own three
counts, and no battle rule is touched.

## Outcome (2026-12-25)

* **Floors for four games:** turns 6 to 10, 1 to 5 (network), 30 to 100 and
  196 to 200. A run takes under a minute once built.
* **Nothing has dropped.** Every count the documents record for these saves is
  met or beaten. In the long game (654 empire turns), single run: gross 192
  (97 on 2026-12-18), treasury 119 (43), grants 387 (307), research 407 (344),
  maintenance 653 (652). Battle stars of the long game: bases right at 176 of
  186 (174 of 190 with the early saves).
* **Dice.** With floors taken from 8 dice, chance tripped one in each of three
  runs with other dice. Taken from 32, with a wider margin, none in two runs.
* **Loose ends.** `original.rs` was already right on every set. The section
  test failed on two saves of one map (turn 1, one relation, nine players);
  corrected, it passes on all 335 saves on the PC, copies included.
* **Proof.** With an empire's own labourers paying 19 AU a turn instead of 20,
  the treasury fell under its floor in two games (98.0 of 654, floor 104.6;
  22.5 of 36, floor 23.6) and the run failed. Undone.
