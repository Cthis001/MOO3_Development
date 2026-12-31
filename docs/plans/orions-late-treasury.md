# The New Orions' treasury late in a game (row 7.4)

After one turn the New Orions' treasury came out 2.3% short of the original's on
turns 200 to 250 and 10.9% on turns 250 to 385
([late empire figures](late-empire-figures.md)).

## Plan of execution

1. Split the treasury's change over single turns into its lines, in both games,
   with several dice changed before the save loads.
2. Find which line has the gap and trace it.
3. If it is a rule, correct it as protocol 140 with the old rule kept for older
   saves. If not, write down why and change no rule.
4. Look at what is left once that cause is set aside.
5. Plan row, hand-off, pull request.

## Outcome, 2026-12-31: a bug of the original we correct on purpose, no rule changed

Taxes, budget items, maintenance and labour agree. The whole gap is in what the
treasury gets back for scrapped warships.

At Easy the New Orions keep 200 warships in reserve and scrap the oldest beyond
that, but spare the designs they began the game with. The original does not save
which designs those are, so once a save is loaded it scraps them too, at half of
up to 34,473 AU each ([bug 205](../original-bugs.md)). The port always spares them,
as a game that was never loaded does.

All the turns compared come from games of the original that were loaded and then
played on. The saves show it (New Orions' ships of starting designs):

| Games of the original | At the start | At the end |
|---|---|---|
| Played without a break (`q3`, `q5`) | 173 on turn 100 | 173 on turn 264 |
| Loaded on turns 101 to 142 and played on (9 games) | 172 or 173 | 67 on turn 251 |
| Loaded on turn 200 and played on (`g3_6`, `q3`, `q4`, `q5`) | 172 or 173 | 67 on turn 251 |

67 is what is not in reserve and so never scrapped: system ships and orbitals.
Unbroken games lose starting ships only now and then, a few at a time.

With the same forgetting copied into the port for a test (three dice a turn):

| New Orions' treasury after a turn | as the port plays | with bug 205 copied |
|---|---|---|
| Turns 200 to 250 | -2.33% (z -5.1) | -0.16% (z -0.5) |
| Turns 250 to 385 | -10.94% (z -7.9) | -0.05% (z -0.1) |

Nothing is left beyond chance, so the correction stays and no rule changes. Single
turns still differ by up to 150,000 AU either way.

`crates/moo3-sim/tests/empire_compare.rs` has a switch for such games,
`MOO3_LOADED=1`. On the turns looked at one by one (`q3`, 200 to 206) what the treasury
starts the turn with then agrees to the AU.
