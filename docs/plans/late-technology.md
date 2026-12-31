# Plan: do technology levels run ahead of the original's in games carried on from late saves? (row 7.4)

Measured on 2026-12-29 ([whole games](whole-games-auto-run.md), "Leads"): from the original's saves of turns 150 and 200, the levels of the fields of study
came out about 4% higher in the port 50 turns on, in all 20 empires. In whole games begun in the port there was no such difference. Protocols 93 to 135 have
changed many rules since.

## Steps

1. **Is it still there?** Play the same saves on again with today's rules, more dice each, and from other turns too (50, 100, 125, 175). If it is gone: the
   figures here, no rule changed, stop.
2. **Which part?** Field by field and school by school: levels, points gained, the split over schools and fields.
3. **Single turns.** From the original's autosaves a turn apart, late ones first: research points, their split, costs, overruns, bonuses and completions for
   each empire, the dice changed in the save before it loads.
4. If a rule differs: trace it in the original's program and port it behind protocol 136, the old rule kept in `PastRules`; lines in `past-battles.txt` and
   `past-ruins.txt`, `driver.sh parity`, the `planet_screen` tests and the 247 older saves of `MOO3_RE\saves134\go.txt`.
5. Plan row, handoff, one pull request.

## Outcome (2026-12-31)

**It was still there, it was a rule, and it was in new games too. It is the original's now (protocol 136).**

The table of the fields of study has seven rows, but what reads it (`0x555690`) skips the one with the id `Antar`. So nobody in the original has the Antaran
field, and the Energy school's points all go to the field Energy. The port opened it to every empire, where it took about half of those points for the whole
game. It gives nothing: no technology opens through it.

Levels in the port less the original's, the mean of the empires (12 to 20 from the late turns, 46 and 50 from turn 1; the New Orions apart, who show the same).
Four dice each from the late turns, one from turn 1:

| From turn | To turn | Energy, before | Energy, now | Antaran, before | All levels, before | All levels, now |
|---|---|---|---|---|---|---|
| 1 | 50 | -1.68 (z -17) | -0.08 (-0.7) | 0 | -6.3% (z -4.3) | -0.2% (-0.1) |
| 1 | 100 | -2.04 (z -14) | +0.04 (0.3) | +1.9 | +0.7% (z 0.5) | +0.5% (0.4) |
| 100 | 150 | -1.20 (z -16) | -0.14 (-1.8) | +3.2 | +2.5% (z 6.9) | -0.1% (-0.5) |
| 150 | 200 | -1.08 (z -14) | -0.06 (-0.8) | +5.4 | +3.4% (z 10) | -0.2% (-0.6) |
| 200 | 250 | -0.98 (z -6.4) | -0.33 (-2.7) | +6.7 | +4.0% (z 6.8) | -0.4% (-1.2) |

The other five fields, the research points and the points gained match, before and now. Whole games had looked alike because only the sum was compared: the
Antaran levels cost twelve times as much and come late, so at turn 100 what they add makes up for the two levels Energy lacks.

Single turns were not needed: the whole gap was in one field. The tool is `crates/moo3-sim/tests/technology_compare.rs`, the tables and scripts are in
`MOO3_RE/tech136`.

The -0.33 left from turn 200 to 250 was looked into since and is chance ([energy-late-turns.md](energy-late-turns.md)).
