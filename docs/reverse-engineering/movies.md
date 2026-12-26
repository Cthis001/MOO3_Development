# Full-screen movies (plan 6.7)

The original ships 13 Bink movies as loose files in
`GameAssets/Common/FSMovies` (`Movies.mob` is a separate archive). All
are Bink revision `i`, with one sound track. Most are 800 x 450 at
29.97 frames a second; the logos are 800 x 600 and 640 x 480.

`moo3_data::bink::Header` reads a file's header: frame count, size, rate
and sound tracks.

## When each plays

| Movie | When | Where in the original |
|---|---|---|
| `Infogrames bumper.bik`, `qsilogo800600.bik`, `intro_w_sound_1k.bik` | At start-up | `0x4c52e2` queues them (with `0x417bc0`) from the start-up state, unless the movie switch at `0x97a061` is off or the game was started with arguments (`0x77c690` > 1 sets `0x9eba73`). The rewrite plays them in the order the publisher's logo, the developer's logo, then the intro. |
| `spaceending.bik`, `fifth_x_win.bik`, `Senatewin.bik` | The local player wins | `0x4b9850`: table `0x902700`, indexed by the win's kind at `0x9c04a8` (conquest, Antaran, diplomatic; `moo3_sim::victory::kind`) |
| `defeat.bik` | The local player loses or dies | `0x4b9866`: table `0x90270c`, indexed by the death reason at `0x9c04ac` (every entry is `defeat.bik`); `0x4b9859` uses its last entry directly |
| `senate_election.bik`, `first_x_.bik` to `fifth_x_.bik` | As a turn ends, the last one the turn set for the local player (5.10) | The last stage of `tGameStateProcessGameTurn` slot 5 (`0x4d2654`): while game `+0xf4` is below 6, and the movie switch is on, `0x4aeff0` plays table `0x900fe8`'s entry for it; then it sets `+0xf4` to 6 (as `0x4ad168` does when a game starts). The senate's election start sets 0 (`0x5c24a0`, when the local player has a seat, the same players who get `SenateElectionStarts`). An empire newly added to Antaran X artifact `k`'s holders sets `k + 1` (`0x464ac0`, only for the local player). The port keeps the turn's list in `TurnReport::movies` and plays `TurnReport::movie` for the player before any ending movie. |

## Playing them

The game decodes the movies itself (`moo3_data::bink`, plan 9.54), from the
player's own install. Nothing is converted or written to disk, and no other
program is needed.

* One thread decodes the pictures and holds at most eight ahead. Another decodes
  the whole sound track, which goes to the mixer at its own rate. The map music is
  held while it plays.
* The movie's clock starts once the first picture and the sound are ready, after
  two seconds at most for the sound. Late frames are dropped.

* A movie is drawn in the middle of the original's 800 x 600 screen at its own
  size (`0x466530`), so the 640 x 480 Infogrames logo has a border all round. The
  port keeps that border and scales the rest to the window.
* The text of the endings ("THE GHOSTS OF YOUR PEOPLE CRY OUT..." in `defeat.bik`) is
  part of the movie's picture; the game draws none. In the files it stays at least 32
  of the 800 pixels clear of both sides, in all four endings.
* Each movie is a game state of its own (`tGameStateFSMovie`, `0x4c3c60`): Escape,
  Space or a mouse event (kind 3, value 2; which button was not traced) ends it and
  the next one starts. Other keys do nothing. In the port any mouse button skips.
  A movie whose file is missing ends at once (`0x4c3cb0`).
* The intro is 154 seconds long.
* The opening plays only when the port opens on the main menu, as the original
  skips it when started with arguments.

With `--no-movies`, or the option off, the movies are skipped, as the original
skips them when its movie switch is off.

## The Bink files

There are 163: the 13 above, and 150 clips in `Movies.mob` (142 ambassadors in
`Movies/Diplomacy`, 400 x 299 at 15 frames a second with no sound, and 8 suns in
`Movies/Suns`, 128 x 128 with an alpha plane). All are revision `i`, and all sound
is the cosine-transform kind (track flag `0x1000`), so the decoder does only those.

The layout of the format is publicly known. The code is this project's own; its
fixed tables were read from the original's `binkw32.dll` (file offsets below).

**File.** After the 44-byte header each sound track has a largest packet size, a
rate with flags (`0x2000` stereo) and a number, in three lists. Then come the
packets' offsets, one per picture and one for the end; the lowest bit marks a
picture that needs no other. A packet holds each track's sound (a 32-bit size, then
the data) and then the picture.

**Pictures.** An alpha plane (header flag `0x100000`), brightness, red difference,
blue difference; a 32-bit size stands before the alpha plane and before the
brightness. A plane is rows of 8 x 8 blocks and ends on a 32-bit boundary. Bits are
read lowest first.

* A plane starts with the code trees of nine lists: block kinds, kinds inside
  doubled blocks, colours, bit patterns, movement across and down, averages of
  whole blocks, averages of changes, and run lengths. Before each row of blocks, a
  list that has run out is topped up; a count of 0 ends it for the plane.
* A tree is one of sixteen fixed prefix codes (`0x39f50`) with its symbols in a
  sent order. Colours are two halves, the high one coded by the last high one.
* Ten block kinds: unchanged, doubled to 16 x 16, moved, runs along one of sixteen
  orders (`0x3a0a8`), moved plus differences, frequencies, one colour, moved plus
  frequencies, two colours with a bit pattern, and plain colours.
* Frequencies are sent in the order at `0x3a060`, by size from the largest, in
  groups of twenty that split into fours and then ones. They are weighted by one of
  sixteen steps: tables at `0x3a4c0` for whole blocks and `0x3c500` for changes.
  Both are MPEG's standard matrices, stored row by row though they are written in
  diagonal order, times the step and the fast transform's factors, rounded through
  single precision. The code works all 2,048 values out exactly.

**Sound.** Blocks of 1,024 values (2,048 from 44.1 kHz), each channel by itself: two
values in full, a loudness for each band of hearing, then runs of values of one
width. The inverse cosine transform gives the samples, and the last sixteenth of a
block fades into the next.

**Checked.** Every picture of all 163 files is the same as FFmpeg's, every pixel of
every plane; the sound differs by at most 2 of 32,768. A picture takes 0.3 to 7 ms.
`real_movies_decode` keeps three of the files to sums taken from FFmpeg's output.
The colours are turned to red, green and blue as television levels; this was
compared with FFmpeg's, not with the original's screen.
