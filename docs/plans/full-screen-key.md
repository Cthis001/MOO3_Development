# Alt+Enter switches to full screen and back (row 7.15)

Asked for by cthis, 2026-12-28, after QA saw that neither F11 nor Alt+Enter does anything. **An addition of the
port's**: the original has no such key and hands on nothing pressed with Alt (`0x6e5040`), so no key of its own is lost.

## As it was

The client had no full screen of its own at all, only a window that can be made as large as the screen, and
`Settings.ini` says nothing of it.

## Change

* `full_screen.rs`: what a press of Enter does. Alt+Enter, without Ctrl (AltGr is both) or Shift, switches. A held key
  switches once, and its repeats stay taken until it is let go, also when Alt goes up first: they would confirm a
  question or send a text otherwise. A press the system only repeats to a window that comes to the front is taken too.
* `App::window_event` asks it before anything else, so it works in the menus, in battles, in movies, with a text box
  open, while a game loads and while a turn is played, and nothing else sees the key.
* Full screen is a window without a frame over the whole of the monitor it is on. The screen's resolution stays, and
  the window comes back where and as large as it was.
* Not remembered: the game starts in a window as before.
* The player's README names the key. The hot key list `?` shows is a picture of the original's text and stays.

## Tests

* Unit tests of `full_screen.rs`.
* In a running window: main menu, map, a text box open, a battle; size before, during and after, and that Enter did
  nothing else.
