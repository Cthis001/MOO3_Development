# Late research points: a rule or chance (row 7.4)

The thread before (star energy after turn 200, PR 855) left one lead: over the
25 turns that follow a save from turn 200 on, empires gain about 7% fewer
research points than in the original, all fields together. It rested on four
games.

## Plan of execution

1. **More data.** New games of the original on auto-run, from the saves of
   turns 101 to 200, with every autosave kept.
2. **Single turns.** Each save played one turn in the port, with several dice,
   against the original's next save (`crates/moo3-sim/tests/research_compare.rs`).
   One turn leaves little room for chance to add up.
3. **Split the points** by source (what planets buy, the budget's additional
   research, ruins, diplomacy) and by empire.
4. **Settle it.** Where a source is off, find the planets or figures that
   differ, read the original's code for them, correct it as network protocol
   137 and keep the old rule for older saves. Where nothing is off, record that
   and change nothing.
5. **Measure again**, single turns early and late, then stretches of 25 turns.
6. **Checks**: format, clippy, all tests, `driver.sh parity`, the named saves
   and the 247 older saves.
7. Plan row, hand-off, pull request, merge once Windows and Linux are green.
