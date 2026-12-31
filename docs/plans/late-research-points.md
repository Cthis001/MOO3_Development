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

## Outcome (2026-12-31)

**It is a rule, two of them, both corrected (`PROTOCOL` 137).** Every figure is
the port less the original after one turn from the original's own save, in per
cent of the original's points; z is how many standard errors that is from none.

| Games, turns | Empire turns | Before | Both corrected |
|---|---|---|---|
| Computers, 8 games, 36 to 100 | 576 | -0.41 (z -3.3), the first one corrected | -0.01 (z -0.1) |
| Computers, 4 games, 200 to 251, where the causes were found | 68 | -3.61 (z -5.2) | +0.30 (z +2.0) |
| Computers, 5 other games, 145 to 251, not used to find them | 427 | -3.20 (z -8.6) | +0.05 (z +0.5) |

In four more games (turns 104 to 249, 595 empire turns) single empires with few
points move the mean too much; weighted by points the computers go from -2.1% to
-0.1%. The New Orions agreed all along.

**1. Terraforming for the wrong people.** The viceroy decides how much of a
planet's money terraforming wants. The port went by the climate the owner's race
likes; the original goes by the people with the most there, and rounds the
step's cost up ([planet-governor.md](../reverse-engineering/planet-governor.md),
[terraforming.md](../reverse-engineering/terraforming.md)). Empires that rule
many planets of other races, as they do late, put money into terraforming that
the original puts into research. In one game an empire was 11.7% behind for it.

**2. Regions a system still lists.** The budget's additional research is bought
in price steps over the empire's research capacity. The original adds to that
capacity the research of every region a star system lists for the empire besides
its planets: its regions on planets nobody owns, and regions it lost that never
came off the list ([economy-turn.md](../reverse-engineering/economy-turn.md)).
In the saves the capacity is up to 150 above the planets' sum, and those
regions' research follows it (23.9 against 24.4, 50.7 against 51.0, 37.6 against
39.6; 128 against 150 in the worst case, where the regions' own buildings are
left out of the quick sum).

**Stretches of 25 turns**, the measure the lead came from: the same saves and 8
dice, points gained in all fields together, New Orions left out.

| Stretches | Empire stretches | Before | Now |
|---|---|---|---|
| 200 to 400 | 47, of 4 games | -6.8% (z -2.3) | +0.4% (z +0.2) |
| of them computers | 25 | -2.5% (z -0.6) | -1.6% (z -0.4) |
| of them the player's empire | 22 | -11.6% (z -3.1) | +2.7% (z +1.7) |
| 100 to 200 | 48, of 8 games | -0.3% (z -0.2) | +1.8% (z +1.1) |

Four games are few: such stretches cannot show a difference of a few per cent.

**Not a rule as far as seen: the player's empire in my late games.** One turn on,
its additional research is up to 6% of its points lower in the port. In the same
games up to turn 101, where the original's own auto-run played, the budget item
is mostly the same to the unit; it differs from the first turns after I loaded
the save and switched auto-run on. In the stretches above, from games on auto-run
throughout, the player is not behind. It is that switch: the original drops it
within the turn, and the empire is a person's again
([traced since](bombed-only-in-the-port.md)).
