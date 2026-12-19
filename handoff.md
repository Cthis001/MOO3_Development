# Handoff: executables rebuilt from main c91c20e, 2026-12-19

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in one place,
[`docs/project-plan.md`](docs/project-plan.md). Older handoffs:
`git show a9c3dda:handoff.md` (QA v14 in-game screens, 7.13, PRs 436-441),
`git show 1d52d92:handoff.md`, `git show 4daaa90:handoff.md`,
`git show aeb72f9:handoff.md`, `git show fbb33bd:handoff.md`.

## What this thread did

cthis asked for new executables from current main, after PRs 436-442
merged. No code changed. In the main checkout (on `main`, at
`c91c20e`, the PR 441 merge):

| Build | Where | How |
|---|---|---|
| Release (what threads run, and what the Linux PC's QA copies over the share) | `target\release\moo3-client.exe`, `moo3-headless.exe`, `moo3-relay.exe` | `cargo build --release --workspace`; it was already up to date with `c91c20e` (exes from 02:35 that morning, after the 02:29 merge), so cargo rebuilt nothing |
| Player package | `target\dist\` and `dist\MOO3-0.1.0-windows-x64.zip` (with its folder) | `tools\package\package.ps1` (dist profile, about 6 minutes) |

Each place has a `BUILD_COMMIT.txt` naming the commit; the zip holds it
too (added to the zip after the script ran). Checked: both headless exes
print their usage, and the dist headless played 5 turns (seed 1).

## Notes for the next thread

- The Linux PC (HERMES.md) reads
  `\\192.168.86.242\moo3_development\target\release\moo3-client.exe`,
  the main checkout's release build, so a release build there is all it
  needs; nothing is copied by hand.
- `package.ps1` zips before a `BUILD_COMMIT.txt` can be written into the
  folder; write it, then `Compress-Archive -Force` the folder again.

## What is next

Unchanged from the QA v14 thread (row 7.13): the turn-1 map's extra
lanes from Unuk and missing task force icons; the Resolving panel's sound
and its bombardment and ground versions; the HISTORY graph's
click-to-pick turn, scroll bars and drop-down; the overview's "Project
status" lines; star names on the LOCATION map. Then section 5's order:
7.8 (a playable game), 4.12, 7.4.
