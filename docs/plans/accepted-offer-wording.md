# Plan: which sentence says that an empire accepted an offer (row 8.6)

QA sent one Exchange Items offer from `qaB_mid_t100` with other dice each time. The port's report of turn 101 read
"Our diplomats have returned from the ... Empire. They have accepted our offer." (DIPLO006) four times out of four;
the original showed DIPLO006, DIPLO005 and DIPLO004.

## Steps

1. Read how the original picks a report's text (`0x5cc4c0` and what it calls), and how the port does.
2. Count the picks kept in the original's saves (`SITREPSV`, last byte of a line), for accepted and refused offers and for all reports.
3. If they differ, make the port pick the same way. If that takes dice from the turn, it is a turn rule (protocol 135, `PastRules`); if not, the client alone.
4. A test, the notes in `sitreps.md`, the plan row, the handoff, one pull request.

## Outcome (2026-12-30)

**The original**: `0x5cc4c0` takes `rand() % (columns - 4) + 4` through the reporter's slot 24 (`0x5cd790`, which only calls C `rand()`, `0x7bc1f0`).
That is one of the row's three texts, and it is kept with the report. `rand()` is not the game's own dice (game `+0xb0`), so nothing in the turn depends on it.
Its seed is set only by a star map test state (`0x4dbe1b`, `0x4dbffd`), and 93 places in the program draw from it.

**Its saves** (7,319 files, 4,227 different report lists; first, second, third text):

| Report | First | Second | Third |
|---|---|---|---|
| All with a text drawn | 17,096 | 17,159 | 17,452 |
| `AcceptedOffer` (DIPLO004, 005, 006) | 112 | 111 | 133 |
| `DeclinedOffer` (DIPLO007, 008, 009) | 37 | 26 | 32 |
| `CounterOffer` (DIPLO010, 011, 012) | 1 | 2 | 2 |

A third each, within chance (all: chi-squared 4.2 on 2 degrees of freedom). A report carried in several saves of one game counts in each.

**The port** took the turn plus the report's place in the list, modulo 3. So the same place on the same turn always gave the same text, whatever the dice.

**Changed**: `sitrep::drawn_pick` draws by chance from the seed, the turn, how many numbers the turn drew and the report's place.
It draws nothing from the turn's dice, so no protocol number, no `PastRules` entry and no lines for old saves are needed.
A saved game shows the same sentences when it is loaded again. Lines of an original save keep the text saved with them, as before.
