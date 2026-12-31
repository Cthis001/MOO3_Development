# Handoff: how spies fare in the field and in prison (row 7.4), 2026-12-30

## What this thread did

[Plan and outcome](../../plans/spy-fates.md). Protocol 131.

* **Spies leave prison less often, as in the original.** Over 37 of its games 144 of its prisoners got back into the field where the port expected 209;
  now it expects 155, within chance. The original misreads one number of its own table ([bug 225](../../original-bugs.md)), below.
* **Spies get into the field as often as in the original** (2,459 against 2,450). The gap the thread before saw was how it was counted: a spy sent again to the
  empire it was at last looks, when it fails, as if it was never sent.
* A game begun from a save of the original opens with its spy offices' edges over each other. They were 0 until the first turn was over.

## How the original misreads a number, for whoever checks the other tables

* **The reader:** `0x6e6230` calls `0x6e6210`, which calls `0x6e70c0`. It passes over leading blanks, takes a `-` or `+`, then takes *every* digit in the cell
  and passes over anything else. It does not stop at a point. Only the reader for whole numbers does so; decimals (`0x6f3da0`, `0x6f3f70`) are read properly.
* **So a cell is misread when** it has a fraction or any other mark between digits and the code reads it as a whole number:
  `-1.5` is -15, `0.5` is 5, `1,000` is 1000, `10-20` is 1020. A plain whole number, or one with a word after it, is the same either way.
* **In the port:** `rules::diplomacy::atoi` (and its twins in `rules::government`, `dea`, `starsheet` and `ground`) stop at the first other character: -1.5 is -1. That was
  taken from [economy-tables.md](../../reverse-engineering/economy-tables.md), which said so wrongly and is corrected. `rules::diplomacy::all_digits` reads as the original does. Only
  `SpyRules::misc` (`MiscMissionRollMods` in `SpyMissionDieMods`) uses it so far. The spies' other sheets have no fraction in a whole-number cell.
* **To check the rest:** make those readers print each cell where `atoi` and `all_digits` differ, load the rules once, and look at each table named. A change to a turn rule needs its
  own protocol and flag. `MOO3_RE/spyfates128/memtab.py` reads a table out of the running original to confirm one.

## Checked

* `spy_odds` over 3,453 turns of 37 games: the table is in the plan. Recorded rolls of the running original on four turns add up and lead on as the port's do.
* A unit test for a fingered prisoner. All 2,247 tests pass on this PC.
* Parity, the `planet_screen` tests and the loading of two old saves (PSILON turn 52, `dea_t201`): results are in pull request 840.
* New lines in `past-battles.txt` and `past-ruins.txt`, and `rules-131.moo3save`.

## Left

* Spies in the field are still lost a little more often in the original (1,638 against 1,541 of 11,536, 2.8 spreads). Dead empires, lost contact and changed oppression are not it.
* The other tables' whole numbers with fractions, as above.
* What [the thread before](../../handoffs/pending-diplomacy/handoff.md) and those before it list under "Left" stands, but for its lead on spies' fates, which this thread took.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* `spy_odds` in `crates/moo3-sim/tests/autosave_compare.rs` gives each spy's own odds from the spies' part of the turn alone. 37 games at 30 seeds take 15 minutes at idle priority.
* Reading the original's code again showed nothing, twice; the table's values in its memory did. When code agrees and results do not, compare what the code reads.
* `MOO3_RE/spyfates128/go.py SAVE TURNS TAG` loads a save in a copy of the original and records every spy roll with its modifier (`trace.py`); `chk.py` sets the modifiers beside the
  table. It needs a copy of the install in `orig/`.
* The older rule is `PastRules::spy_fractions_cut`, true for every build before 131.
