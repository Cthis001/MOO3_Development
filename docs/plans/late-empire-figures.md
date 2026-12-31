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

## Outcome, 2026-12-31

**The largest gap was a rule: what planets earn by trade.** A spaceport trades
with the planets of its own star and of the stars linked to it. In the original
those links are lanes, off-road links and wormholes (star slot 64, `0x6d4e40`,
walks all of the star's links). The port left the wormholes out, so planets at
a star with a wormhole earned too little. Corrected as `PROTOCOL` 138; older
saves keep the old rule (`wormholes_untraded` in `PastRules`).

Single turns of 13 games of the original, turns 200 to 250, three dice each:

| Trade of the empire's planets | before | after |
|---|---|---|
| Computer empires (3,739 empire turns) | -0.33% (z -11.5) | -0.03% (z -2.9) |
| New Orions (663) | -1.17% (z -6.9) | -0.10% (z -2.9) |
| Worst single empires | -9.5%, -7.5% | the planets traced agree to the unit |

A tenth of the gap is left; the median empire is at +0.02% (z +0.6), so it may be
chance, but that is not settled. Taxes collected follow: -0.085% before, -0.065%
after (z -4.8), so they still have a small gap of their own.

On turns not used to find it (17 stretches between turns 250 and 385, played on
in the original for this) wars throw the sums about, so the median empire tells
more: -0.09% (z -2.8) before, -0.05% (z -1.6) after.

The parity check has a fifth set, turns 241 to 251 of one of these games
(`floors_late`, [floors](../parity/floors.md)). It fails with the old rule.

## Gaps left as leads

* The New Orions' treasury: -2.3% (z -5.1) on turns 200 to 250 and -10.9%
  (z -7.9) on turns 250 to 385. Traced since: [bug 205](orions-late-treasury.md), no rule.
* One planet (game `h3_5`, star 24, orbit 2) is bombed in the port on 31 of 51
  turns and never in the original. It alone puts its empire 2% short of people
  and 6% short of farms. Explained since: [the measurement, no rule](bombed-only-in-the-port.md).
* Infrastructure -0.10% (z -11): on some single turns it rises by about 10 in
  the original and with none of the dice in the port.
* One empire (game `p5_3`, empire 9) has 1.4% fewer people and 4.6% fewer
  government areas after a turn. The same.
* Taxes collected -0.065% (z -4.8), and the last tenth of the trade gap.
* Task forces +0.7%, ship queues +0.4%.
