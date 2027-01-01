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
     `+8`), it presses the sitrep button. The report waits when its button
     is pressed while a note is up (`0x44dd80` calls `0x4ee2a0(1)`), which
     the turn does only when there is news
     ([sitreps.md](sitreps.md#when-it-opens-by-itself)).
5. The box's DON'T SHOW MASTER'S NOTES check (`0x4ee860`) and the game
   options' `showMastersNotes` (`0x41efd0`, `0x4acc40`) both turn every
   note off or on (`0x4ee220`). The port remembers it from one start of the
   program to the next, and cthis decided to keep it so (2026-12-31).

6. That check (`0x4ee790`) also changes the button of a note that has a next
   one: ticked, it says CLOSE and closes; unticked, NEXT again.
7. The `m` key (small `m` only; the key table's `0x4a`) asks for the notes
   again (`0x452620`). With a note up it presses the box's button. With none,
   `0x4ee2b0` goes over the list from last to first and calls `0x4ee2f0` on
   every note of the screen that asked last (manager `+0x18`, which `0x4ed8a0`
   sets even with notes off). So the screen's first note is left showing and
   all of them are marked seen, whatever `MinTurn`, the seen flags and the off
   switch say. The galaxy map asks only as it is set up (`0x450220`), so on
   the map after a screen has closed `m` shows that screen's notes, not the
   map's. A screen that asks for none (Victory's HISTORY tab) leaves the
   last one's.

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
  * `button`, `press_next` and `close`, and `tick` for the check;
  * `again` (`0x4ee2b0`), the `m` key;
  * `saved` and `load_saved` (`MASTERSV`).
* Its tests, and `masters_notes_from_the_install` in `tests/systems.rs`,
  run the Planet screen's chain. The chain shows Plan1, then Plan2 and
  Plan3 by NEXT; Plan4 waits for turn 5.
* The client draws the box (`moo3_client::masters_box`, below) and
  keeps the flags in its saves.

**The box (`0x4ee2f0`).** The `MastersNotesDialog` layout is reused
while it is up: NEXT fills it again in place.

* The record handed to it is the note: number, screen, size, `Hpos`,
  `Vpos`, `MinTurn`, next note, then three text keys. The loader builds
  them as `MH_`, `MT_` and `MP_` and the row's name, in that order
  (`0x909266`, `0x90926a`, `0x90926e`).
* `DlgTxt00` (the line under the title bar) gets `MH_`, the heading.
  `DlgTxt01` (`SR000000`, the scrolling text) gets `MT_`, the long text.
  `DlgTxt02` (the black strip near the bottom) gets `MP_`, what to do
  next. `DlgTxt03`, the button's words, gets `MNTXT_03` (NEXT, the
  button calls `0x4ee970`) when the note has a next note, else
  `MNTXT_02` (CLOSE, `0x4ee890`).
* Its height follows the `MT_` text. The text is measured (`h`, its lines and
  one more, "Text heights" in `ui-layouts.md`) and
  `SR000000` is made that tall. `h` is then held to at most 165
  (`0xa5`): `TxtDspl1` is `h + 3`, `TxtDspl0` `h + 5` and `DlgRect`
  `h + 130` (`0x82`). The layout's own box (264) is for `h` = 134. The
  strip, the check and the button keep their distance from the box's
  bottom by their `AUTOPOS` (38, 9 and 7 pixels).
  So a note up to 168 tall always fits, and its bar goes (flag `0x40`):
  "Your Home Solar System" is just that, 11 lines and one more of 14.
* Its place: `Hpos` 0, 1 or 2 sets both ends of `DlgRect`'s `AUTOPOS`
  across (`+0x24`, `+0x2c`) to 0, 0.5 or 1, and `Vpos` both ends down
  (`+0x28`, `+0x30`). The box goes to the left, centre or right (top,
  centre or bottom) of its parent, the rect at 1,20, 798 by 535.
  `GMap1` (left, bottom) runs from 260 to 555 down the screen, as the
  original's screenshot shows.
* `WSize` is read into the record and never used: every box is 375
  wide.
* The check (`DlgBtn01`, `0x4ee790`) is shown ticked when notes are off
  (manager `+0`).

**Who asks.** The 34 calls to `0x4ed8a0` each push their screen number:

| Screen | Calls |
|---|---|
| 0 galaxy map | `0x4513be` (`0x450220`, as the galaxy map is set up) |
| 1 galaxy map, task force | `0x44d041` |
| 2, 3 system survey, forces | `0x588f5a`, `0x490206`; `0x58b71b` |
| 4 planet | `0x572b5d` |
| 5 sitrep | `0x44df3f` |
| 6, 7 planets info, location | `0x4cc32a`, `0x4cc50a` |
| 8 encyclopedia | `0x44e32e` |
| 9, 10 technology research, matrix | `0x458cd7`, `0x45b54a` |
| 11, 12 finance budget, ledger | `0x4230ba`, `0x422f0b` |
| 13, 14 empire policies, development plans | `0x42bd2a`, `0x42d3db` |
| 15, 16 personnel leaders, espionage | `0x448453`, `0x4484e3` |
| 17, 18, 19 foreign diplomacy, senate, matrix | `0x435b6a`, `0x43b67b`, `0x4373db` |
| 20, 21 shipyards design, fleets | `0x51cf96`, `0x516196` |
| 22, 23 victory overview, conditions | `0x45df85`, `0x45ea6f` (the screen's tabs 0 and 2) |
| 24, 25, 26 combat schedulers | `0x47f94a`, `0x484e5a`, `0x486b0a` |
| 27, 28, 29 space combat, bombardment, ground combat | `0x4d9ee6`, `0x4420d1`, `0x442daf` |
| 30, 31 task force, army creation | `0x4def06`, `0x4b4561` |

The 34th is CLOSE's own call (`0x4ee8ff`).

**In the client** (`moo3_client::masters_box`, `Hud::ask_notes`):

* Each frame, when what is up maps to another screen number than the
  last one asked, that screen asks (`masters_box::screen_of`). The galaxy
  map asks once, as a game loads and at each turn's start, and before the
  SitRep opens (`Hud::galaxy_opens`), so `m` after the SitRep has closed shows
  the SitRep's note. When it shows a note, the sitrep
  that the options open each turn waits until the box closes with no
  note left, as manager `+8` does.
* Every screen asks (plan 9.30). The star system screen asks as
  it opens and on its SURVEY and FORCES buttons (2, 3), and picking a star
  on the map no longer does. The port's ground force screen asks as army creation
  (31).
* The box takes every click while it is up. Of the hot keys only Space and `m`
  get through, its button (`0x4ee240`): Escape does nothing. The map behind goes on,
  though, so `b` and the keys that move it work, and Ctrl+S and Ctrl+O come before
  the gate ([ui-layouts.md](ui-layouts.md#keys-behind-panels-notes-and-questions-922)).
  The screen behind, its bars too, shows at half its light: the
  layout's whole-screen rect `MstrNote` holds `c4white_semi` (white, alpha 128)
  with brightness 0 (`+0x3c`) and opacity 1 (`+0x40`), so it is drawn black
  (`0x7151c0`, `0x747280`). QA saw it on the map and on Finance (2026-12-25);
  before that the port left the screen as it was. The questions to quit leave
  a quarter instead (`0x7770a0`).
* `off` follows the GAME OPTIONS setting, and the DON'T SHOW check sets
  both. A game with no player shows none.
* The port's saves keep the seen flags (save version 8). A game loaded
  from an original's save takes its `MASTERSV`.
* Against the original's screenshot of `GMap1`, the box's place, size,
  words and button match. The one difference is that the port's lines in
  the scrolling text are about 15 pixels apart, where the original's are
  14. This is the port's line step for all its scrolling texts, not this
  box's.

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

## In a network game

`MASTERSV` is loaded in a network game as in any (`0x4ed750`), by the host and the guests.
Its flags are those of whoever wrote the file: a guest who is sent the host's save gets the
host's, one with the same save of their own keeps theirs (`0x4b14b0` leaves the section out
of the comparison). The port: a player who resumes or rejoins a game takes the notes seen in any
of their own saves of it, and those kept as they were read, else the host's save's flags. A
network game keeps them in the saves folder's `Notes`, one small file for each game and empire
(`saves::keep_notes`, `saves::notes_seen`), as an autosave is from before its turn's notes are
read and a rejoin saves nothing. A network save loaded alone uses that file too. A single-player
save has its own flags only, as in the original.
