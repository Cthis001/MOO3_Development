Master of Orion 3, rewritten
============================

This is a new program that plays Master of Orion 3 with the original game's
own pictures, sounds, music, movies and rules. It does not include any of
them: you need the original game installed (the GOG version works).

Running it
----------

Start moo3-client.exe: it opens on the main menu, as the original does.
NEW GAME lets you choose your race and name your empire. It finds the original game where GOG's installer
recorded it, in this folder or the one above it, or in
C:\GOG Games\Master of Orion 3. If your copy is somewhere else, start it
with --install "D:\path\to\Master of Orion 3", or set the environment
variable MOO3_INSTALL_DIR to that folder.

    moo3-client.exe --play --galaxy A        play the first empire on a large galaxy
    moo3-client.exe --play --load "Turn 12"  carry on a saved game
    moo3-client.exe --multiplayer            set up a network game
    moo3-client.exe --help                   every option

On the map: drag to pan, scroll to zoom, Home to see the whole galaxy, Shift+Enter
or the TURN button to end the turn. GAME MENU has Options, Save Game, Load
Game and Quit Game.

Movies
------

The original's movies play if FFmpeg is installed (on PATH, or named by the
environment variable MOO3_FFMPEG). Without it they are skipped. Options can
turn them off.

Where your files go
-------------------

Saved games:  %APPDATA%\MOO3\Saves   (or MOO3_SAVE_DIR)
Settings:     %APPDATA%\MOO3\Settings.ini   (or MOO3_SETTINGS)

moo3-headless.exe plays games with no window, for testing:
moo3-headless.exe --galaxy B --turns 100 --time
