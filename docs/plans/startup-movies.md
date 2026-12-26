# The start shows both logos and the intro (row 6.7)

QA on build 2182f81: the original shows the Infogrames logo, the Quicksilver
logo and the intro; the port the Infogrames logo, then the menu.

## Why

The movies were never left out: rows 6.7 and 9.54 play them from the player's
install with the game's own decoder. But `next_movie` emptied the queue each time
it started a movie, since PR 174, so only the first of a queue ever played. An
ending movie queued behind a turn's movie was lost the same way.

## What the original does (read from the program)

* `0x4c5230`, state 0: with no program arguments and the movies on, the three are
  put on the state stack, the last to play first.
* Each is a state of its own (`tGameStateFSMovie`). `0x4c3c60` ends it on a key
  press of Escape or Space (`0x1b`, `0x20`), or on a mouse event (kind 3, value 2);
  every other key does nothing. The next movie then starts, so Escape skips one
  movie, not all. Which mouse button value 2 is was not traced: any button skips
  in the port.
* `0x4c3cb0`: a movie whose file is not there ends at once.
* `0x466530`: a movie is drawn in the middle of the 800 x 600 screen at its own
  size. The Infogrames logo is 640 x 480, so it has a border all round (as in QA's
  pictures); the Quicksilver logo is 800 x 600 and fills it; the rest are 800 x 450.
* The intro is 154 seconds long (4,623 pictures at 29.97 a second). QA's 45
  seconds were cut short with Escape.

## Steps

1. `movie::next_of`: the next movie of the queue that opens, the rest kept. Tests:
   the order, a missing file passed over, an empty queue.
2. `movie::skips`: Escape and Space, each for one movie; a held key counts once.
   Other keys do nothing while a movie plays.
3. `movie::fit`: a movie smaller than 800 x 600 both ways keeps its share of that
   screen. The 800 x 450 ones still go to the window's edges.
4. The opening plays when the game opens on the main menu, not in a run told what
   to play (`--load`, `--play`, `--host` and so on). `--screenshot` and the
   headless program never open the window that plays them.
5. Run the real client: both logos and the intro in turn, a skip of each, a
   missing file.
