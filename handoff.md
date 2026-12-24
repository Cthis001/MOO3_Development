# Handoff: the Orion Senate over turns (row 8.5, part 2), 2026-12-23

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoffs before are
`git show 1beb248:handoff.md` (the SitRep's links finished),
`git show 3d571bc:handoff.md` (the Finance ledger),
`git show 33fa0da:handoff.md` (SitRep events and links),
`git show 65d445e:handoff.md` (the Victory screen) and
`git show 201aa30:handoff.md` (the ORION SENATE tab, part 1): their "Left" and
"For the next QA" still stand, and so do the older ones they name.

## What this thread did

Branch `claude/project-thread-5rri3x`. Plan:
[`docs/plans/8.5-senate-over-turns.md`](docs/plans/8.5-senate-over-turns.md);
write-ups: `docs/reverse-engineering/senate.md` ("The AI's proposals",
"Measured over turns") and `ui-layouts.md`, "Foreign office: Orion Senate".

* **Bills.** A computer empire whose candidate bills all weigh 0 proposes the
  first of them, as the original does (bug 126). That is how isolations come
  up; the port never proposed one before.
* **Election.** The tab opens by itself, after a turn and on a load, while the
  player still has a vote to give; the SitRep stays shut that turn. The ballot
  shows both rulers' portraits, names and flags, starts at ABSTAIN, and locks
  once a vote is given. ABSTAIN is a pill button with its own picture, not a
  check box; it starts pressed, as the exe chooses it (`0x43ae20`).
* **Law panel.** A click on a law opens it. "Ignore this law?" sends the new
  order `IgnoreLaw` (the original's `0x28`): the law does nothing to that
  empire, and each other member takes it badly every turn.
* **Saves.** An election's candidates (found again on a load, as the original
  does), the ballots cast, the laws' years and the laws ignored. These count in
  the state's hash (save version 15), so **the port's own older saves no longer
  load**; the original's `.gam` files do.
* The SitRep's "... is awaiting your response." is one of the original's own
  three wordings (`BILLPR01`), so it stays.

## Left

* The panels' 15-frame slides, and the SitRep button's blink when an election keeps it shut.
* `ground::weighted_draw`, which other parts of the AI share, still counts
  entries of weight 0 in its average. The original drops them. Not changed,
  since it reaches far beyond the senate.
* The original was not run again: its rate of bills is known from its own
  saves and one watched run, not from a set of runs over turns 2 to 20.

* Found on the way, not from this thread: 9 of the 18 save tests
  (`crates/moo3-sim/tests/original.rs`) fail on the saves of turns 196 to 200
  in `MOO3_RE/saves_install_2026-12-23` (map, natives, task forces,
  spaceports, migration, units' experience). Main at 201aa30 fails the same
  ones with the same figures; on `MOO3_RE/savegames_backup` all 18 pass.
* `movie::tests::real_movie_plays_through_ffmpeg` fails now and then on a
  busy PC: it plays against the clock.

## For the next QA

On a game at turn 21: the tab opening by itself, the portraits' and flags'
places, and the greyed ballot after a vote. (ABSTAIN starting pressed is
settled: QA's shot of the original has the dark top edge.) On a game with a
law in force: the law panel's place and row heights, and its last line ("#LQ05LAW#" and the
like, bug 127).
