# Handoff: bot3, the second Linux QA PC, 2026-12-28

bot3 is a Linux Mint PC for network checks between real PCs and more QA. Its own
copy of these notes, with more detail, is `~/moo3-port-test/handoff.md` there.

## What works

Checked by a screenshot of each game's main menu.

* **File share:** the Windows PC's `moo3_development` is mounted read-only at
  `/mnt/moo3_development`, and is set to come back after a restart.
* **The original (1.2.5):** `~/moo3.sh`; prefix `~/.wine-moo3`, in an 800x600 window.
* **The port (build 3c23ab27, checksum matches):** `~/moo3-port.sh --menu`; prefix
  `~/.wine-moo3-port64`. Builds go in `~/moo3-port-test/`.

## Not checked

* Playing or loading a game, sound, and any network play.
* Whether the share comes back after a restart.
* The firewall rule: the setup script opens port 25711 to the home network only, but
  reading the rules back needs the administrator password.

## To know

* bot3 can't write to the share, so not to its `Saves` folder either. That takes one
  more step with the owner's password.
* It is slow: i5-5200U, 8 GB of memory, Intel HD 5500. Don't judge the port's speed
  there, and expect several games at once to be slow.
* Passwords are typed only on the PC itself.

## Next

A QA thread: a network game between bot3 and another PC on the same build, starting
with whether each finds and joins the other, then the fixes on plan row 4.12.
