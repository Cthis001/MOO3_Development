# Extra QA copies of the original and the port (Linux QA PC)

`qa_copy.sh` runs a second (third, ...) original MOO3 and port client beside the
first ones. Each game has its own Wine prefix and its own invisible 1600x900 screen,
so nothing shows on the desktop, no other window can cover it, and its pointer and
keys are its own. Copies are `b` (default) to `e`: `COPY=c qa_copy.sh ...`.

| | First copy (A) | Copy B | Copy C |
|---|---|---|---|
| Original: prefix, screen | `~/.wine-moo3`, `:0` | `~/.wine-moo3-b`, `:101` | `~/.wine-moo3-c`, `:103` |
| Port: prefix, screen | `~/.wine-moo3-port64`, `:0` | `~/.wine-moo3-port64-b`, `:102` | `~/.wine-moo3-port64-c`, `:104` |
| Logs | | `~/moo3-qa-b/` | `~/moo3-qa-c/` |

Copy B is set up on the QA PC, with the script at `~/moo3-port-test/qa_artifacts/qa_copy.sh`.

## Commands

```bash
Q=~/moo3-port-test/qa_artifacts/qa_copy.sh
$Q start orig;  $Q menu orig          # start, skip the intro, stop on the main menu
$Q start port --menu                  # newest ~/moo3-port-test/build-*; or PORT_EXE=... $Q start port --menu
$Q click orig 622,93,3                # LOAD GAME, then wait 3 s
$Q click orig 200,268,1 652,448,18    # second save in the list, LOAD, wait for the map
$Q shot  orig /path/orig.png          # 800x600 picture
$Q click port 152,577                 # same coordinates in the port: the FINANCE tab
$Q key   port Escape
$Q move  port 400,300                 # hover
$Q shot  port /path/port.png          # scaled to 800x600; FULL=1 gives the 1280x800 window
$Q status
$Q stop                               # or: stop orig, stop port
```

* Coordinates are the original's 800x600 for both games, as in `hc.sh`. A click is
  `x,y[,seconds to wait[,button]]`; button 3 is the right one.
* `start` closes this copy's old run of that game first. The two games can be driven
  at the same time.
* Another copy: `COPY=c $Q setup` (12 s, 2.8 GB). Close copy A's games first; it
  refuses while they run, and never overwrites a copy.
* Take a movie with `FULL=1`. Without it `shot port` keeps only the middle 1066 of the
  window's 1280 pixels, where the 4:3 screens are. A movie is wide and fills all 1280, so
  its sides, and the ends of the text in the closing movies, are missing from the picture
  though they are on the screen. The same goes for the sides of the galaxy map.
* Saves: copy B's original reads and writes only
  `~/.wine-moo3-b/drive_c/GOG Games/Master of Orion 3/SaveGameFiles`. The port of copy B
  lists those too and keeps its own in its prefix (`AppData/Roaming/MOO3/Saves`).
  To compare a new save, copy the `.gam` there while the game is closed.
* The load list's order differs between the games: look at a picture before clicking.
* On the original's map Escape opened nothing after a SitRep, but it can bring up the
  end-game question: look before clicking on.

## What to know

* `reload_orig.sh`, `reload_clone.sh`, `guard.sh` and `hc.sh` are copy A's (`:0`): do not
  use them for copy B. `guard.sh` has no use here, as nothing else is on the screen.
* The original of copy B runs as `moo3origb.exe` (a copy of `moo3.exe` that `start` makes
  beside it), so a kill by name meant for copy A's `moo3.exe` cannot match it.
* Close copy A's original only with `WINEPREFIX=~/.wine-moo3 wineserver -k`, never by
  process or window name.
* The port of a copy runs as `moo3-port-b.exe`, so `pkill -f moo3-client.exe` in copy A's
  script leaves it alone.
* The invisible screen has no DRI3, so the port draws on the processor (Mesa's lavapipe).
  Without that its window stays black. Do not measure the port's speed there, and judge
  fine points of blending on `:0`.
* Keys need a window manager, so each screen runs its own `xfwm4`.
* Three games at once gave a load of 7 on the PC's 4 cores, with 8 GB of memory free. A
  third full copy fits in memory but will be slow.
* LAN games: the copies share the network, so only one can host on port 25711.

## Checked, 2026-12-24

Copy B's original and port loaded NEWGAME T2, opened and closed screens by click and key,
and ended a turn, while copy A's original ran and took a click of its own. Copy A's saves
and settings kept the same checksums, and the desktop's pointer did not move. Copy A ran
on a spare invisible screen for this, not on `:0`, to leave the desktop alone.
