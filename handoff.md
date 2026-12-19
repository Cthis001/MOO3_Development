# Handoff: screens match the original, QA v10 (7.11, 2026-12-19)

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in one place,
[`docs/project-plan.md`](docs/project-plan.md). Older handoffs:
`git show aeb72f9:handoff.md` (7.10), `git show fbb33bd:handoff.md` and
`git show bdad1b5:handoff.md`.

## Local builds (side thread, 2026-12-18)

`target/release`, `target/dist` and `dist/MOO3-0.1.0-windows-x64.zip` in
cthis's checkout were rebuilt from main at `c1a8499`, before PRs 420 to 431,
so they are now behind main. Each build folder has a `BUILD_COMMIT.txt`
with the commit and the build time; rewrite it after any rebuild so QA can
tell which commit an exe is. The Linux PC's share `MOO3_Development` is
the checkout itself, so `target/release/moo3-client.exe` is the exe it copies.

## What this thread did

QA report v10 tested main c1a8499. Its Game Menu, foreign office
portraits, turn-2 Senate news and chamber picture items were already
fixed on main by PRs 420 and 424 to 426. I fixed the rest, one PR for
each item, PRs 428 to 431 (plan row 7.11):

* **Map (428).** The port drew the galaxy upside down. The original has y
  growing down the screen, measured on its turn-1 capture
  (`MOO3_RE/observed/screens/t0.png`) against the save's star places.
  `Camera`, `shapes.wgsl` and `nebula.wgsl` now draw y down. A game opens
  on the home star at 6 pixels a parsec of the 800 by 600 screen
  (`Camera::open_on`). Home still fits the whole galaxy.
* **Encyclopedia (429).** It opens on the last topic read, or on topic
  `EROR` ("Welcome", `TFMetThe`, "Please make your selection.").
* **Technology (430).** The RESEARCH tab lists schools in the original's
  map order (EB, MC, EN, BS, PS, SS). Opening the screen picks Economics,
  and a school shows its first upcoming possibility in the pane.
* **Planets (431).** The list runs in system and orbit order, the
  homeworld among its system's planets. Specials are named from
  `wsSpecials`. The LOCATION map is at the original's 0.65 scale,
  centred on the picked star.
* **Multi-Player IP.** No change. The port fills it from its own
  `lastIPAddress`; the QA PC never used the port's LAN join.

## What is next

* Row 7.11's "Left" list. The one that matters most is the sim's
  `research::map_key`. The saves keep schools and fields in an order
  that compares ids from the last letter. The sim sorts them differently,
  and that may change the order research points flow. Check it against
  the autosaves before changing it, since it moves golden hashes.
* Plan "Next up" is unchanged: 7.8 (a playable game) first.

## Notes for the next thread

* Captures of the original on this PC: `MOO3_RE/observed/screens`
  (`t0.png` map, `o_planets.png` and `o_planets2.png` planets) with their
  saves in `MOO3_RE/observed/saves`. Compare a port screenshot with:
  `moo3-client --load "<save>" --click x,y --screenshot f.bmp --mute --no-movies`.
  In the 1280 by 800 window the bottom tabs are at y 770 (TECHNOLOGY x
  172, PLANETS x 841) and ENCYCLOPEDIA is at 960,12.
* The decompiled functions from this thread are in `MOO3_RE/out/qa10_*.c`.
* Writing a file from PowerShell 5 with `Set-Content -Encoding utf8` adds a
  byte-order mark. That breaks the `.wgsl` shaders: wgpu fails to parse
  them at start.
