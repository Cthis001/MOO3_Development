# Plan: a coverage map of the original's game-rule functions

Row 2.14 in [`project-plan.md`](../project-plan.md). cthis asked (2026-12-21)
whether functions in the decompiled original can be compared with the port's
to see what still needs writing. Ghidra's output has no original names, so a
name-for-name match is not possible. This plan matches by evidence instead.

## Goal

One document, `docs/parity/function-coverage.md`, that lists the original
`moo3.exe`'s game-rule functions and, for each, says which Rust module covers
it, or that nothing in the port does yet. Engine plumbing (drawing, memory,
files, sound, UI widgets, networking, third-party libraries) is left out.
A script makes the map again whenever the port or the RE notes change.

## What "evidence" means

A function in the original is a **game-rule function** when at least one of
these holds, and no engine sign outweighs it:

1. It reads a spreadsheet by name: its strings include a `.mob` table name,
   column heading or row tag from `Spreadsheets.mob` (the same join
   `tools/re/colstrings.py` makes).
2. It is a virtual method of a game class (vtables in `MOO3_RE/out/vtables.json`):
   `tGameState*` turn steps, `tQuery_*`, `tAI*`, `tSCAI_*`, empire, planet,
   ship, leader, senate, spy, diplomacy and so on, but not `tUI*`, `tSR*`,
   surfaces, decompressors or screen states.
3. An RE write-up in `docs/reverse-engineering/` (other than the engine and
   UI ones) cites its address.

Engine signs: picture, sound, movie or layout file names; UI, surface and
widget classes; the address ranges the first pass named as third-party
(zlib, libpng, FreeType, GameSpy, Winsock wrapper, CodeWarrior runtime).

A port module **covers** a function when:

* **Cited**: a Rust file in `crates/` names its address (the port's habit:
  `` (`0x61e6d0`) `` in comments). Strongest.
* **Same data**: no citation, but the Rust code reads the same spreadsheet
  names the function reads. Likely, not certain.
* **Traced only**: an RE write-up explains it, yet no Rust file cites it or
  reads its data. Worth a look.
* **Not looked at**: none of the above. The real gap list.

Small helpers with no strings of their own that only rule functions call are
counted under their callers, not listed one by one.

## Steps

1. Refresh the function index from the Ghidra project (`FunctionIndex.java`,
   read-only) so names added since 2026-12-09 show.
2. Write `tools/re/coverage.py`: reads the function index, vtables, the
   spreadsheet archive, the RE docs and the Rust sources; prints the map as
   Markdown plus a full TSV kept in `MOO3_RE/out/` (outside the repo).
3. Check a sample by hand: a few "cited" and "not looked at" functions,
   decompiled, to see the classes are honest. Tune the engine filter.
4. Write `docs/parity/function-coverage.md`: how to read it, totals by
   subsystem, and the gap lists (traced only, not looked at), biggest first.
5. Add row 2.14 to the plan, write `handoff.md`, open the PR.

## Limits, said up front

* Function boundaries and the call graph come from Ghidra's analysis; a few
  functions may be split or merged wrongly.
* "Same data" can be wrong both ways: a port module may read a column for a
  different rule, and the original may read data through a helper.
* A function covered in spirit but not cited (the port written from the
  manual or the autosaves) shows as a gap until someone adds the address.
  That is the point: each gap is cheap to check and then either cite or fix.

Nothing from the original goes in the repo: no decompiled code, only
addresses, Ghidra's labels and the spreadsheet names the functions read.

## What the first run found (2026-12-21)

Run on the Ghidra index refreshed 2026-12-20 (14,610 functions) against main
at `dd84eeb`. Full numbers and lists in
[`function-coverage.md`](../parity/function-coverage.md); the per-function TSV
is `MOO3_RE/out/function_coverage.tsv`.

* 2,519 functions (1.12 MB of code) are game rules. By bytes, 69% are
  **cited** by a Rust file, 4% share their spreadsheet data with the port,
  15% are **traced** in a write-up but not cited, and 9% (759 functions,
  110 KB) are **unseen**.
* The unseen bytes sit mostly in four places: economy class methods
  (`tEmpire`, `tSector`, `tMoon`, the DEA classes; 30 KB), space combat AI
  goals (`tSCAI_DestroyEverythingActionGoal`, `tSCAI_MissileIntercept`,
  `tSCAI_FighterIntercept`, `tSCAI_GroupAttack`; 23 KB), diplomacy
  (`tDiploMatic` and the treaty message classes; 17 KB) and the galaxy's
  star classes (`tNeutronStar`, `tBlackHole`; 14 KB).
* 2,288 functions (390 KB) could not be placed: no strings, no class, and
  called from both rule and engine code (containers, fixed-point maths,
  object lookups) or from nowhere Ghidra could see (callbacks). The map says
  nothing about them.

Hand check (decompiled in `MOO3_RE/out/cov_sample.c`, not committed):

* `tPlayerConfigChoices_v1` (`0x601ae0`), listed as an unseen rule at first,
  only copies fields into a buffer. That led to the **save/load** kind: any
  function calling the field copier `0x6eb550` (739 of them) is the save and
  network format, left out of the rule lists.
* `0x556500` loads `TechTables` / `SpeciesPrefs` (a column per species, a
  row per research school). No Rust file names that table: likely a real gap.
* `tIntelligenceOffices_v48` (`0x68acd0`) rolls a die and picks one of
  several outcomes through the spy's virtual checks. `moo3-sim/spies.rs` cites its neighbours (slots 37, 38, 56, 57, 61)
  but not this one: worth checking against slot 37's code.
* `tEmpire_v111` (`0x6791a0`) clears a block of the empire's fields: probably
  covered by the port's own new-turn resets, but nothing says so.
* `tSCAI_DestroyEverythingActionGoal_v3` (`0x5438c0`) is the computer's battle
  goal; `combat-and-columns.md` names the class but no Rust file cites this
  slot.

So the lists are a good place to look, not a verdict: each row needs a
minute's look to become "cited" (add the address as a comment where the port
does it) or a gap worth a plan row.
