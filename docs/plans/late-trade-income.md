# Trade income and research over late turns (row 7.4)

QA played save kl200 on for 14 turns from turn 200, once in each game (build af8b3b25,
protocol 138). The Finance ledger's Inter-Civilization Trade was 4,154 in both at first. The
original stayed between 3,898 and 4,452; the port rose nearly every turn from 4,265 to 5,483,
then fell to 4,480 on the last. Research points available ended at 6,718 and 7,089.

## Plan of execution

1. **What the item is made of.** Trade agreements: their number, size and value, partner by
   partner, in QA's autosaves of the original and in the port turn by turn.
2. **Chance first.** The port from the save with many dice, changed before the save loads, as a
   person who gives no orders. Where do the original's figures fall among them?
3. **The two suspects**, wormhole trade (138) and late research (137), switched off one at a
   time with the same dice.
4. **More of the original.** The same save played on in the original with other dice, and the
   late games with a save every turn: how agreements begin, grow and end there and in the port.
5. **Settle it.** A rule: read the original's code, correct it as protocol 141, older saves keep
   the old rule. Chance: no rule changed, written down here.
6. Checks, plan row, hand-off, pull request, merge once Windows and Linux are green.

## Outcome, 2026-12-31: chance, no rule changed

**What the item is.** At turn 200 the player has three trade partners (empires 3, 9 and 10).
Each economic agreement pays its value times its size, and the value creeps up by about two
hundredths a turn. So the income climbs while all three stay, in both games alike, and drops
by hundreds or thousands when one ends. They end when an empire declares war, which is dice.
QA's port game kept all three until its last turn; QA's original lost empire 3 on turn 203.

**The same save with other dice**, as a person who gives no orders. The port: 60 dice. The
original: 11 more dice and QA's first run (QA's second had the same turns up to 202, so it is
not counted twice). Trade income a turn:

| Turn | Original: lowest, median, highest | Port | Mean gap |
|---|---|---|---|
| 205 | 4,056, 4,822, 4,935 | 1,410, 4,739, 5,014 | z -3.2 |
| 208 | 0, 5,060, 5,210 | 0, 4,210, 5,521 | z -1.3 |
| 211 | 0, 4,344, 5,564 | 0, 3,437, 5,439 | z -0.1 |
| 214 | 0, 1,289, 5,559 | 0, 3,437, 5,760 | z +1.0 |

Games that keep all three partners earn the same: 5,111 and 5,102 on turn 208, 5,378 and
5,318 on turn 211. QA's 5,483 lies inside what the original does too. The gap on turn 205 is
the port being *lower*: empire 3 had left in 26 of 60 of its games by turn 203 and in 3 of 12
of the original's, which chance allows (about one time in three).

**Treaties and partners.** No more in the port: 1.4 partners and 1.1 treaties on turn 214,
1.5 and 1.1 in the original.

**Research** does not sit above the original's: 6,669 on turn 214 against 6,878 (z -1.4),
6,427 against 6,655 on turn 208 (z -2.3). It does not follow the trade income; it follows the
planets the player loses.

**The two suspects.** 30 dice each without wormhole trade (138), without the late research
rules (137) and without both: trade income on turn 214 is 2,294, 2,803 and 2,990 against
2,846 with them, all within chance of the original's 2,269.

**Other late games.** 14 stretches of the original with a save every turn (turns 101 to 250),
every tenth turn, three dice, turns 2 to 4 after the save: agreements between empires end on
0.80% of turns in the port and 0.77% in the original (by game, z 0.1); new ones come as often
(201 in 10,770 empire turns, 68 in 3,594). After four turns the player's trade income is
-0.2% off and research +0.4%, the computers' +0.4% and -0.9%, all within one standard error.

**A trap on the way.** The first port runs showed empires 7 and 8 keeping big fleets at home
that leave at once in the original, and planets lost only there. That is bug 104: after a
load every task force gets new orders. The client copies it when it opens a save of the
original (`Fleets::relist`); a probe has to call it itself.

**A real difference found on the way, not traced: one strike from a big fleet kills too many
people.** With that in, planets under a big fleet empty faster in the port. In 8 games of each
from this save, looked at for stars 50 and 52, the first strike on a planet of 42 to 49
million leaves 4 to 13 in the original and mostly 0.01 in the port; planets of 20 to 26
million are left with 0.1 to 6 in the original and with none in the port. The original needs
two or three turns for a planet, the port mostly one (two port planets took longer). By turn 210 star 50's eighth planet was empty
in 22 of 40 port games and none of 11 of the original's, star 52's fifth in 18 of 40 and 1 of
11. The player's three planets at star 10 go in 20 of 40 and 3 of 11, which may be why its
research is a little lower in the port. Settled the same
day: [a rule, corrected](big-fleet-bombardment.md).
