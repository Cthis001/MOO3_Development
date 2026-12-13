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
| `senate_election.bik`, `first_x_.bik` to `fifth_x_.bik` | Not traced | `0x4aeff0` appends an entry of table `0x900fe8` to a file name, indexed by its object's `+0xf4` when under 6. The names suggest a Senate election and the five Antaran X stages. |

## Playing them

Bink is a closed format. The only full decoder outside RAD's library is
FFmpeg's, so the rewrite does not carry one. `moo3_client::movie` runs
the player's own `ffmpeg`, from `MOO3_FFMPEG` or else from `PATH`.

* One process turns the pictures into raw RGBA frames. A reader thread
  holds at most eight frames ahead.
* A second process turns the sound into 44.1 kHz 16-bit stereo, which is
  handed to the mixer whole. The map music is held while it plays.
* The movie's clock starts once the sound is ready, after two seconds at
  most. Late frames are dropped.

With no FFmpeg, or with `--no-movies`, the movies are skipped, as the
original skips them when its movie switch is off.
