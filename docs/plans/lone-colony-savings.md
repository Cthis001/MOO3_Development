# Plan: a lone colony's savings (row 7.4)

Question (QA, a network game of 1.3, build df588ca1): Celtsi III, its empire's only colony, sends nothing to the treasury for
over 70 turns while it saves up 45,099 AU. The turn after a second colony is founded it sends 30,475 AU at once. Does
the original do that? And why do the top bar and the LEDGER differ on those two turns?

1. Read the rule in our notes and code: when a planet sends a gift, and who gets the empire's grants.
2. Check both against the original's program (`0x6993b0`, `0x65d830`, `0x67cba0`, `0x675800`).
3. Set the original's own saves of one-colony empires beside that reading, turn by turn: grant, balance, income, gift.
   Then play one turn from each in the port and compare the same figures.
4. Check whether an Original and a 1.3 game differ.
5. The LEDGER's beginning balance: read it in the original's saves beside the treasury.
6. If ours differs, fix it (protocol 169). If not, change no rule and write the fault down in `original-bugs.md`.

## Result: as in the original, no rule changed

Two things came together, and the original has both.

**Why it sent nothing.** The empire's grant goes to the planets that asked, or to the ten neediest when none did
(`0x65d830`). Nothing there looks at the number of planets or their balance, so a lone colony gets all of it, every turn. A planet
that got a grant plans no gift (`0x6993b0`, `jg 0x69954f`). The second colony asks for money, takes the grant, and the first is
free to send. The original's saves, empires with one colony, the New Orions left out:

| Grant | Gift | Turns |
|---|---|---|
| 1 or more | 0 | 10,580 |
| 1 or more | above 0 | 0 |
| 0, balance over 1000 | above 0 | 5 |
| 0, balance over 1000 | 0 | 31 (27 held no more than ten turns of income, 4 had no industry area) |

The other 1,254 turns had neither a grant nor 1000 AU. In 30 of the turns (28 of them of empires with two or three colonies) a planet
passed every other condition for a gift, had a grant, and sent none; all 27 such planets without a grant sent one.

**Why it had so much.** On turn 1 its player switched Planet Econ AI off and set the shares to military 81.0%, improvements 17.0%,
research 2.1%. From turn 13 the military queue was empty, from turn 16 the improvements too, and an empty queue's share stays in
the balance. The same game replayed without the two Econ AI orders never holds more than 5,474 AU there. The original skips the
split (`0x64f5bc`), orders no ships (`0x629a6f`) and leaves the money over (`0x69a8e0` to `0x69a982`) in the same way. Its only
saves with Econ AI off (one planet of EVON, turns 25 to 35) agree: played from turn 30 to 35, ours holds 1,956 AU against
1,941, with the same income, product and research.

**Who switched it off.** The player's own order on turn 1, the same turn as the shares and the queue. In the port only that order
(`SetViceroy`) changes the switch in a running game, and only a click on Planet Econ AI gives it: not a network start, a resume, a
rejoin or auto-run. Fresh network games have it on.

**Original and 1.3** share this code; no rule here asks for the version.

**The top bar and the LEDGER.** The original notes the LEDGER's beginning balance after the spending and before the turn's income
(`0x673713`). Treasury = beginning + taxes + own labour + senate dues + gifts less 5% in 10,982 of 11,005 turns. Zchapaa, turn 204: treasury
35,910, beginning 0, gifts 35,741. Ours on turn 79, 31.4k against 455, is the same thing. On turn 78 the LEDGER already counts the gift
that reaches the treasury a turn later, as the original's does (`+0x330`).

Written down as [original bug 237](../original-bugs.md).

**One turn played in the port against the original's next save** (2,129 turns of empires with one colony): grant exact in 74%, gift in
all (none was due), balance in 59% and within 5% in 81%, income in 87% and within 5% in 95%.

**Not proven.** No save of the original shows a balance of tens of thousands that came about this way; that part rests on its code and on EVON. From
turn 25 to 30 of that game ours holds 2,235 AU against 1,635, with a ship still queued and the player's orders unknown.
