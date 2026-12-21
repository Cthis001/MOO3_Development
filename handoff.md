# Handoff: RE audit, the original's reverse engineering against the port (2026-12-21)

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in one place,
[`docs/project-plan.md`](docs/project-plan.md) (new section 9). The previous
handoff (two threads: Resolving Remaining Space Combats, 8.1 and 8.2, PR
#467; Planets screen A to D, 7.10, PR #465) is `git show 27c7266:handoff.md`;
its "left open" lists are now rows 8.1, 8.2 and 9.25.

## What this thread did

cthis asked for a bottom-up comparison of everything the reverse engineering
found with where the port is, the plan updated with the findings, threads
set to work on them, and a list of what cannot be resolved for cthis to
review. Docs only: no code, no player build. Branch
`claude/project-thread-pq4d5m`, pushed, no PR opened, nothing merged.

- Ran `tools/re/coverage.py` and `cut_sheet.py` again on main: refreshed
  `docs/parity/function-coverage.md` and `function-cut-sheet.md`.
- Listed every asset of the install (3,776 game files in the loose folders
  and eleven `.mob` archives) against what the port loads; every one of the
  43 layout files and 509 layouts against what the client opens; and swept
  every RE write-up, `original-bugs.md`, `manual-vs-game.md`, the decisions,
  designs and plan for open items, each checked against `crates/`.
- Wrote:
  - [`docs/parity/re-audit-2026-12-21.md`](docs/parity/re-audit-2026-12-21.md):
    the findings with sources (write-up section, exe address).
  - [`docs/parity/re-audit-unresolvable.md`](docs/parity/re-audit-unresolvable.md):
    30 items for cthis (U-01 to U-30): 3 cannot be done (GameSpy,
    `Victory0_1.aif`, `textdrawA`), 5 about assets and screens the original
    never uses, 9 traces that may never succeed, 13 decisions.
  - Plan section 9 (rows 9.1 to 9.43) and "Next up" item 6.
- Working files are in `C:\Users\c_thi\MOO3_RE\re_audit_2026-12-21`
  (`assets-unused.tsv` lists all 1,996 unused files; `re-open-items.md`
  every rule item with its source; `screens-audit.md`; `assets-audit.md`
  with every layout the port opens; `function_coverage.tsv`).

## Main numbers

- Rule functions: 2,523. Cited 1,224 (includes 153 Covered verdicts), Gap
  29 (in 8.9, 8.10, 8.12), N/A 47, same data 50, unchecked 260 of 150
  bytes or more (8.1 to 8.8) and 913 under 150 bytes (listed nowhere until
  now: 9.39, 9.40). 2,288 exe functions are not classified at all (9.42).
- Assets: 1,780 used, 1,979 unused, 17 unsure. Unused by kind: pictures
  1,542, movies 150, sounds 181, 3D models 38, layout files 18,
  spreadsheets 29, cursors 18, `.ifl` 3. Biggest groups: diplomacy
  ambassadors (about 500: `Movies.mob` and `Sound/Political` are never
  opened), starbases and doom stars (190, no QSM reader), battle effects
  (about 215), ground unit and bombardment pictures (about 200), small
  planet surfaces (145).
- Screens: 43; 12 ported, 26 partial, 5 not ported (end game, task force
  creation, rollover help, hot keys, network disconnected box).
- Rule items open outside screens: 153, 45 of them in no plan row before.

## The new rows, for starting threads (one row per thread)

- 9.1 Docs: notes out of date (plan rows, a verdict, write-ups) (S)
- 9.2 Direct: blockades (M)
- 9.3 Direct: planet governor goals and colony build choices (M)
- 9.4 Direct: computer settling, scouting and defence (L)
- 9.5 Direct: computer money and policy (S)
- 9.6 Direct: peoples and migration (M)
- 9.7 Direct: economy details, incl. pulling down buildings (L)
- 9.8 Direct: unrest and revolts (M)
- 9.9 Direct: diplomacy and Senate rules (trade research points lost) (M)
- 9.10 Direct: reports the sim never posts (M)
- 9.11 Direct: espionage rules (S)
- 9.12 Direct: space combat fire (L)
- 9.13 Direct: space combat movement and missions (L)
- 9.14 Assets: starbases and doom stars, QSM reader (L)
- 9.15 Assets: battle effects and sounds (L)
- 9.16 Screen: ground combat and bombardment presentation (L)
- 9.17 Direct: ground combat rules (after the staged invasion thread) (M)
- 9.18 Screen: diplomacy exchange screen and the ambassador's text (L)
- 9.19 Assets: ambassador clips, voices and portraits (after 9.18) (L)
- 9.20 Screen: end game screen and race pictures (M)
- 9.21 Screen: rollover help text (M)
- 9.22 Screen: hot keys panel (M)
- 9.23 Screen: task force creation screen (after the Shipyards thread) (L)
- 9.24 Screen: planet screen panels (L)
- 9.25 Screen: Planets screen leftovers from 7.10 (M)
- 9.26 Screen: star system screen battle and queue panels (M)
- 9.27 Screen: galaxy map leftovers (M)
- 9.28 Assets: mouse cursors (S)
- 9.29 Screen: space combat frame (M)
- 9.30 Screen: interface sounds, SitRep, encyclopedia details (M)
- 9.31 Screen: personnel and intelligence panels and pictures (M)
- 9.32 Screen: Technology, Empire and Victory leftovers (M)
- 9.33 Direct: network screens and host migration (with 4.12) (L)
- 9.34 Direct: save import leftovers (M)
- 9.35 Direct: events, Antarans and leaders (M)
- 9.36 Direct: ships and task forces (after the Shipyards thread) (M)
- 9.37 Direct: fog of war in the sim (L)
- 9.38 Verify: 14 spreadsheets no code reads (S)
- 9.39 Verify: 375 small functions, Direct areas (L)
- 9.40 Verify: 538 small functions, QA areas (L)
- 9.41 Verify: 50 same-data functions (S)
- 9.42 Verify: triage of 2,288 unclassified functions (L)
- 9.43 Direct: options saved but doing nothing (S)

Suggested order: plan section 5, item 6.

## Notes for the next threads

- The name test for layouts misses panels the port draws by hand without
  naming them; each screen row should check the client before building.
- Some "unused" pictures count as used only because an opened layout names
  them (237); where the port hides that rect they are still not drawn.
- Row 8.9's "spy office orders 11 and 12" Gap may be stale (the sim has
  `SpyItem`, `SpyOperations`, `SpyRisk`); 9.1 rechecks it.
