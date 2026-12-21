# Handoff: Senate tab and SitRep wording (8.5, 8.6); star panel (8.3), 2026-12-21

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in one place,
[`docs/project-plan.md`](docs/project-plan.md) (rows 8.3, 8.5, 8.6). The previous
handoff (QA report v16 screen fixes, 7.14): `git show a7455b6:handoff.md`.

## What this thread did

Two findings from the visual QA, one PR. No player build was made.

- **ORION SENATE tab (8.5).** The QA read the greyed tab at turn 101 as
  "the Senate does not exist yet". The original's rule is different:
  `0x43bb50` (the foreign office screen) disables `OriSnBtn` (the
  layout's `OriSBtnR`) when the player's seat is -1 (`0x5c0c40`), and
  sets a remembered senate tab back to DIPLOMACY. The senate itself sits
  from turn 1 (`0x5c1000`). In the long-run game only the New Orions have
  a seat (the save's senate members: slot 0 seat 2, the rest -1), so the
  tab is greyed for the player. The port now does the same
  (`main_screen::senate_tab_open`, `SENATE_BUTTON`; the click is refused;
  after a turn that took the seat the foreign office falls back to
  DIPLOMACY). No sim rule was needed: seats were already imported and
  kept.
- **SitRep wording (8.6).** The port already writes every sim report from
  the original's `Sitrep.txt` rows and `wStrings`. The QA's examples
  (`StlTch01` against `StlTch03`, `ENTLD002`, `DIPLO006`) are the three
  alternate texts of one row: the original picks one with `rand()`
  (`0x5cc4c0`: `rand() % (columns - 4) + 4`, kept at the report's
  `+0x78`), so the choice cannot be matched; no string was changed.
  Added: `TechPrototype` (SITRF007, "Good news! ... prototype phase"),
  posted from `0x55e740` (not `0x6574c0`, which posts `TechStartProject`)
  each turn a funded project is at 90% to 100% of its cost. Dropped the
  client's own "Field reached level N" line, which repeated the sim's
  `TechTheoreticalComplete`. New tool:
  `cargo run -p moo3-data --example sitrep_ls -- INSTALL [WORD]` prints
  all 291 report rows with their three texts.

## How it was checked

- Tests: `members_propose_bills_and_vote_for_president` (tab greyed and
  open by seat), `the_sims_reports_read_as_the_originals_texts` (install:
  SITRF007 text; every kind the sim raises has a row with text),
  `projects` tests (prototype band). `driver.sh check`.
- Screenshots in `C:\Users\c_thi\MOO3_RE\qa86`: `before_fo`/`after_fo`
  (turn-100 autosave, FOREIGN OFFICE then a click on ORION SENATE: before
  it opened, after it is greyed and stays on DIPLOMACY),
  `before_sitrep`/`after_sitrep` (turn 101).
- Decompiles: `MOO3_RE/out/sr86_gen.c` (reporter, statement generator),
  `sr86_tech.c` (`0x55e740`, `0x6574c0`, `0x673340`), `qa4_col.c`
  (`0x43bb50`).

## What is left

- `EntourageLeader` (`0x673340`) needs the leader's generated name (8.8).
- `TechStartProject` (`0x6574c0`), `TechProjectComplete`, `TechOverrun`,
  `TechPositiveOverrun` are not raised.
- Underlined, clickable tech, leader and planet names in SitReps: the
  client's text has no underline or link support yet.
- The client's own lines with no original row (refused orders, planets
  won or lost, arrivals, debt) are kept; listed in `sitreps.md` for
  cthis to decide.
- The rest of rows 8.5 and 8.6's listed functions (Victory screen,
  Master's Notes, fog) are not checked.
- The client's pick index counts every empire's reports, so another
  empire's new report can change which alternate a line shows.

## Star panel (8.3), from a parallel thread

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

### How it was checked

- Test `only_stars_the_map_names_open_the_system_panel` (main_screen).
  `cargo test -p moo3-client` (with the install) passes; clippy clean.
  `movie::tests::real_movie_plays_through_ffmpeg` failed once under load
  and passed on the rerun.
- Screenshots of `MOO3_RE/longrun/AutoSave_00100.gam` in
  `C:\Users\c_thi\MOO3_RE\qa83`: `before_click.png` (panel on the neutron
  star, window 313,527), `after_click.png` (ring and "Neutron Star" only),
  `after_click_tali.png` (an explored held star still opens the panel).

### What is left for 8.3

- The zoom band (`+0xe8`): the original hides names and the panel outside
  it; the port has no such band.
- The 47 listed functions (`tNeutronStar`, `tBlackHole` methods in the cut
  sheet), travel past these stars and what ships there suffer: not checked.
- Locate a black hole and a wormhole in a save and compare their clicks
  and System screens with the original.
- Double-click on an unflagged star: not compared with the original.
