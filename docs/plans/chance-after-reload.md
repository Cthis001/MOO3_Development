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
