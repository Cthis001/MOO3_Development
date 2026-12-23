# Handoff: the planet screen as the original's (row 9.24), 2026-12-22

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoff before (the
battle view, which cthis counts as resolved until their play-through) is
`git show 42507b6:handoff.md`.

## What this thread did

Branch `claude/project-thread-t4g7g0`. Plan:
[`docs/plans/9.24-planet-screen.md`](docs/plans/9.24-planet-screen.md).
Findings: `docs/reverse-engineering/ui-layouts.md`, "The planet screen as a
whole (9.24)".

* The planet screen is a module of its own,
  `crates/moo3-client/src/planet_screen/`, in place of the old content
  functions in `main_screen.rs`. Drawing and clicks read the same layers.
* New in it: the star, the system's planets and the value ring; RENAME;
  ENVIRONMENT; DEMOGRAPHIC INFO; MILITARY INFO with GROUND and SPACE;
  terrain and area pictures; funding sliders; the ITEMIZED BUILD LIST.
* New order `Command::SetPlanetName`.
* The figures behind it are in the sim: `region_figures`, `planet_limit`,
  `spending::funding`, `shipyard::turns_left`, `battle::planet_shield`.

## Saves and network

Save version 11, protocol 13, for the new order. Older saves still load;
older builds cannot read new ones.

## Not done

* What is left of the screen is named in row 9.24.
* Clicking your own planet in the system panel still opens the port's older
  build list, not this screen. Whether the original does so was not checked.

## Checked

* fmt, clippy and the workspace tests pass without the install; the client,
  net and data tests pass with it. With the install, the same six tests of
  `moo3-sim/tests/original.rs` fail as before (row 9.55).
* Games of 300 and 200 turns with the install's rules: no panic, two copies
  agree, four machines agree.
* The panels beside cthis's screenshots of the original, by eye:
  `MOO3_RE/colony924` (`orig0.png` to `orig3.png`, `port/sheet.png`; `go.sh`
  takes the port's again). The original was not run here. MILITARY INFO was
  checked with troops and ships put in by hand.
