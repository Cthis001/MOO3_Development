# Plan: chance after a reload as the original's

**Goal:** after loading a save, the port's chances repeat or change as the
original's do, and every machine of a network game still gets the same turn.
Then: are wars declared too often?

**Known before starting** (QA copy B, round 8, build 345925b, turn 200 save)

* The port's two runs from one save were almost the same for six turns, though
  a ground force was added in one. The original's two runs differed from turn 202.
* The port: every draw is `GameRng::stream(seed, [turn, subsystem, object])`, and
  `GameState::from_original` makes the seed from the save's three seeds. So the
  same save gives the same dice, whatever the player does.
* The original is written up as refilling its random table each turn from three
  *saved* seeds (`0x4ae660`). That alone would make reloads repeat, so what made
  QA's runs differ is not known: the player's different orders, a clock, or
  draws whose number changes. **This is found first, not assumed.**
* In the port's run three partners declared war on turns 202 and 205; the
  original kept one partner to turn 215 in two runs.

## Tasks

1. **Trace the original.** Every writer and reader of the seeds (game `+0x18`,
   `+0x1c`, `+0x20`), who seeds the main stream (`0x9d8ec8`), what a load does to
   them, any clock seeding, and which draws happen outside the turn. Then a test
   in the original if the code leaves doubt: one save, twice, the same clicks.
2. **Match it.** A failing test first. Any new number enters the game through
   its start record, so saves replay and network machines agree; the simulation
   itself never reads a clock.
3. **War declarations.** Play the turn 200 save on over many seeds, count who
   declares war on the player and when, and set the original's runs beside it.
   Trace a rule only if the original's runs are outside the port's spread.
4. **Check and record.** fmt, clippy, all tests, network soak; the docs, plan
   row, `handoff.md`; pull request; merge on Windows and Linux green.

**Out of scope:** battles (Combat Scheduler System View, the ceded first battle);
new-game seeds and autosave (their own thread).

## Result (2026-12-24)

1. The same save and orders give the same turn in the original; other orders
   shift most later dice. No clock (`turn-and-multiplayer.md`, "After a reload").
2. The shared steps draw on one stream a turn. On the turn 200 save, taking the
   funds from one project now changes the treasury of all ten other empires and
   the trade income of seven after six turns; before, one treasury by 4 AU.
3. Wars started, per pair of empires in contact and not at war, per turn:

   | Run | Wars | Pair-turns | Rate |
   |---|---|---|---|
   | Original, saves of turns 30 to 100 | 14 | 1,125 | 1.24% |
   | Port before, the same turns, 6 seeds | 75 | 6,246 | 1.20% |
   | Port now, the same turns, 3 seeds | 39 | 3,280 | 1.19% |
   | Original, turns 196 to 200 | 1 | 78 | 1.3% |
   | Port before, 15 turns from turn 200, 21 seeds | 252 | 6,061 | 4.2% |
   | Port now, 15 turns from turn 200, 8 seeds | 86 | 2,320 | 3.7% |

   The turn 200 save holds the player's own declaration of war on Hoririosio,
   which calls in its allies Kinokovi, Muror and Devin; the original's empires
   answer such calls too. Muror stayed out in 13 of 21 seeds, as it did in both
   of QA's runs of the original. The original's own turns after 200 are too few
   to compare with. No rule was changed.

4. "Protests against ..." (asked by QA) is the only wording of `TechOverrun`.
   The port reports it: 16 times to the player by turn 60 in 9 games from a turn
   1 save, 1 to 3 a game, none before turn 38. QA's two in the original (turns
   41 and 61) fit; why QA saw none in the port is not known.
