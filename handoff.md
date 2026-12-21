# Handoff: which stars open the system panel (8.3, part), 2026-12-21

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in one place,
[`docs/project-plan.md`](docs/project-plan.md) (row 8.3). The previous
handoff (QA report v16 screen fixes, 7.14): `git show a7455b6:handoff.md`.

## What this thread did

One item from the visual QA of the turn-100 save, one PR. No player build.

- **The bug.** In the original, a click on an unexplored neutron star draws
  the selection ring and the name "Neutron Star" and opens no side panel.
  The port opened the full system panel (SYSTEM, CREATE GROUND TRANSPORT,
  DEPLOY TASK FORCE) on it.
- **The rule and its source.** `0x56edc0` lays out
  `SectorLevel_SystemInfo` (the panel) only when the star's map entry flag
  (`+0x28`) is set, the map's names are on (`tUIMapDisplay +0xe8`, a zoom
  band) and its fourth argument is 0; else `GalaxyLevel_SystemInfo` (ring
  and name). The flag is set by `0x565380`: the player has explored the
  star, or an empire holding a planet there is in contact with the player
  (`0x5bdf80`), or a debug flag (`0x97a11e`). It is the same flag that
  names a star on the map, already ported as `scene::star_label`. The
  star's kind is not looked at, so black holes and wormholes go the same
  way. Decompile: `MOO3_RE/out/audit1_nav.c` (`0x56edc0`),
  `MOO3_RE/out/qa14_a.c` (`0x565380`).
- **The port.** `main_screen::panel_opens` (that flag). `system_panel` in
  `main.rs` draws nothing without it (the small marker shows instead), and
  the panel's clicks (DEPLOY, CREATE GROUND TRANSPORT, planet lines) only
  work with it. Plan: `docs/plans/8.3-star-panel.md`; RE note in
  `reverse-engineering/ui-layouts.md` ("The selected star's panel").

## How it was checked

- Test `only_stars_the_map_names_open_the_system_panel` (main_screen).
  `cargo test -p moo3-client` (with the install) passes; clippy clean.
  `movie::tests::real_movie_plays_through_ffmpeg` failed once under load
  and passed on the rerun.
- Screenshots of `MOO3_RE/longrun/AutoSave_00100.gam` in
  `C:\Users\c_thi\MOO3_RE\qa83`: `before_click.png` (panel on the neutron
  star, window 313,527), `after_click.png` (ring and "Neutron Star" only),
  `after_click_tali.png` (an explored held star still opens the panel).

## What is left for 8.3

- The zoom band (`+0xe8`): the original hides names and the panel outside
  it; the port has no such band.
- The 47 listed functions (`tNeutronStar`, `tBlackHole` methods in the cut
  sheet), travel past these stars and what ships there suffer: not checked.
- Locate a black hole and a wormhole in a save and compare their clicks
  and System screens with the original.
- Double-click on an unflagged star: not compared with the original.
