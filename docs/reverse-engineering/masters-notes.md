# The Master's notes, science reports and the encyclopedia (5.10)

This covers three systems that plan row 5.10 asked about. For each, it
records what triggers it in `moo3.exe` and what state it keeps.

## The Master's notes

They are tutorial boxes. A screen opens one the first time it is shown.

**The list.** The list lives in the game object at `+0x44` (`0x4ed6b0`)
and covers this machine's player. Each time a game starts (`0x4bda98`),
it is filled from `MastersNotes.txt` (`0x4ed920`):

* A row becomes note `row + 1`. The `NoteNum` column is not read.
* `ScreenID` is one of 32 words, from `kMNGalaxyMap` (0) to
  `kMNArmyCreation` (31). The order is in
  `moo3_data::rules::masters_notes::SCREENS`.
* The box's size `WSize` maps S, M, L to 0, 1, 2. Its place across
  `Hpos` maps L, C, R to 0, 1, 2. Its place down `Vpos` maps T, C, B
  to 0, 1, 2.
* `MinTurn` is a number.
* The original fills one record for every row and sets it up only once
  (`0x4ed670`: `MinTurn` 9999, next note 0). So a cell that matches no
  word keeps the previous row's value.
* A second pass turns `NextNoteID` into the note whose row it names, or
  leaves 0 when no row has that name. `NextScreenID` is not used.
* The note's text is in `wsMastersNotes.txt`, under the row's name with
  `MH_` (heading), `MP_` and `MT_` in front.

**Showing a note.**

1. A screen calls `0x4ed8a0` with its number as it opens. There are 34
   such calls; the bombardment screen, for example, calls with 28 at
   `0x4420d1`.
2. If notes are on (manager `+0`), the call takes the first note in the
   file's order that belongs to that screen. The note must also have
   `MinTurn` at most the game's turn (game `+10`) and not yet be seen
   (record `+0x38`).
3. `0x4ee2f0` shows that note in the `MastersNotesDialog` layout and
   marks it seen.
4. The button says NEXT (`MNTXT_03`) when the note has a next note, else
   CLOSE (`MNTXT_02`).
   * NEXT (`0x4ee970`) shows the next note at once, whatever its turn
     and whether it has been seen.
   * CLOSE (`0x4ee890`) shuts the box and calls `0x4ed8a0` again for the
     same screen, so that screen's other due notes follow anyway. When
     none is left and the turn's situation report is waiting (manager
     `+8`, set by `0x450220`), it presses the sitrep button.
5. The box's DON'T SHOW MASTER'S NOTES check (`0x4ee860`) and the game
   options' `showMastersNotes` (`0x41efd0`, `0x4acc40`) both turn every
   note off or on (`0x4ee220`).

**What is saved.** The `MASTERSV` save section holds every note's number
and its seen flag, in the file's order. `0x4ed770` writes it and
`0x4ed810` reads it back, skipping any number the list does not have.
The three saves in `savegames_backup` show note 1 (`GMap1`) as seen.
Notes change nothing in a turn.

**In the port.**

* `moo3_data::rules::masters_notes` reads the file the original's way.
* `moo3_sim::masters_notes::MastersNotes` keeps the seen flags and the
  off switch. Its methods:
  * `due` and `open` (`0x4ed8a0`);
  * `button`, `press_next` and `close`;
  * `saved` and `load_saved` (`MASTERSV`).
* Its tests, and `masters_notes_from_the_install` in `tests/systems.rs`,
  run the Planet screen's chain. The chain shows Plan1, then Plan2 and
  Plan3 by NEXT; Plan4 waits for turn 5.
* What is left is the client's: drawing the box on the screens that
  open notes, and keeping the flags in the port's saves.

`ShpF1` names its next note `ShpDF`, and no row has that name (bug 87).
So its button says CLOSE, and `ShpF2` follows only through CLOSE's
second look at the screen.

## Science reports

The data holds a science report system:

* `SciRep.txt`, `SciRepDetails`, `SciRepExplains`, `SciRepIntros` and
  `SciRep Text Tags`, with statements for project available, project
  complete, roadblock discovered and its benefit, project sabotaged,
  breakthrough, project knowable and field opened;
* `Roadblocks.txt`, with roadblocks, their time, their positive effects
  and tech modifiers.

The game uses none of it:

* No string in the exe names any of those files or their tables
  (searched as plain and wide text).
* The only trace is the class name `tSciRepStmtInputInfo` (`0x91a628`),
  whose type record (`0x91a640`) nothing builds.
* `0x5ccfb0`, which reads a `Definitions` table's `Tablename`, is the
  diplomacy statement loader (`tDiploMatic`). The science report files
  are not passed to it.

So there are no science reports, roadblocks or breakthroughs to port.
Research news reaches the player through the situation report
(`sitreps.md`). This is logged in `combat-and-columns.md`'s list of
sheets.

## The encyclopedia

The encyclopedia (`tGameStateEncyclopedia`, the `EncyclopediaScreen`
layout, built by `0x4b7fa0`) is a reader for the fixed text in the
string tables. It keeps no state between turns and no save section
holds anything for it. What it reads from the game is its text index
(game `+0x94`, `0x497c30`) and the last topic shown (game `+0x98`,
`+0x30` and `+0x34`). It is a screen for the client to port, with
nothing for the simulation.
