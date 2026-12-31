# Late empire figures: a rule or chance (row 7.4)

The thread before (research points, PR 857) found two rules that only show late
in a game. The parity checks end at turn 200, so other figures may be off late
without anyone having seen it.

## Plan of execution

1. **A tool** (`crates/moo3-sim/tests/empire_compare.rs`): each late save of the
   original played one turn in the port, with several dice changed before the
   save loads, against the original's next save. One line an empire with its
   treasury, income and spending lines, people, food, minerals, production,
   buildings, unrest, ships and troops.
2. **Measure** over the late games in `MOO3_RE/research137/games` (a save every
   turn up to turn 251), and over later turns up to 400 played on in the
   original from the saves in `MOO3_RE/whole92/games`.
3. **List** each figure's gap with its chance spread. Computers, the player and
   the New Orions apart, as the player's auto-run was switched on by hand.
4. **Trace the largest** gap that chance does not explain: which planets, which
   figures, then the original's code. Correct it as network protocol 138, with
   the old rule kept for older saves. If none is beyond chance, change no rule.
5. **Confirm** on games not used to find it.
6. **Checks**: format, clippy, all tests, `driver.sh parity`, the 247 older saves.
7. A late set for the parity floors, if the saves suit it.
8. Plan row, hand-off with further gaps as leads, pull request, merge once
   Windows and Linux are green.
