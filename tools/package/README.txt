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

On the map: drag to pan, scroll to zoom, ? for the list of keys, Shift+Enter
or the TURN button to end the turn. GAME MENU has Options, Save Game, Load
Game and Quit Game.

Alt+Enter, on any screen, switches to full screen and back.

The version at the foot of the main menu is a list: Original or 1.3. It counts
for the games you start or host from then on. A saved game keeps the version it
was started with, and in a network game everyone plays the host's. Version
1.3 puts right faults of the original, more of them with each release.

Playing with others
-------------------

MULTI-PLAYER on the main menu. The host presses CREATE GAME; games on your
own network show in AVAILABLE GAMES by themselves within a few seconds.
REFRESH SERVERS does nothing, as in the original. With version 1.3 picked on the
main menu it searches at once, and says what it found.

To join by address, choose IP Address and type the host's four numbers, one
in each box. Tab goes to the next box; a point does not. Empty a box that
has a number in it before you type a new one. Then press REQUEST JOIN.
With version 1.3 picked on the main menu, type the address in one go, points and
all, or paste it with Ctrl+V.

Firewalls: the host must let in TCP port 25711, and UDP port 25711 for the
search. A joining PC with a strict firewall must let in UDP coming from
port 25711, or AVAILABLE GAMES stays empty; joining by address still works.

Movies
------

The original's movies play from your install; nothing else is needed. Options
can turn them off.

Where your files go
-------------------

Saved games:  %APPDATA%\MOO3\Saves   (or MOO3_SAVE_DIR)
Settings:     %APPDATA%\MOO3\Settings.ini   (or MOO3_SETTINGS)

moo3-headless.exe plays games with no window, for testing:
moo3-headless.exe --galaxy B --turns 100 --time
