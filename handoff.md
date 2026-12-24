# Handoff: section 9's incomplete rows, after PR 508, 2026-12-24

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoffs before are
`git show 16d8caf3:handoff.md` (Economic details and the SPACE tab) and the
ones it names; their "Not done", "Next" and "Left" still stand.

## What this thread did

It compared the original's code and saves with the port row by row, from 9.2
on. Each row's status and each write-up in `docs/reverse-engineering/` say
what changed. The largest pieces:

* **Computer players** (9.3, 9.4): settling, attacks, frontier, local defence
  and research requests as the original's (`frontier.rs`,
  `research_requests.rs`); the governor scraps farms and mines.
* **Economy** (9.6, 9.17, 9.32, 9.65): people keep their own race's bonuses
  under another empire, labourers' income, Forced Labor's Disallowed.
* **Battles** (9.2, 9.14, 9.15): fleets without weapons end in a draw,
  stations' models, missile trails, the combat detail setting.
* **Screens** (9.22, 9.24, 9.26, 9.27, 9.32): queue entries and sliders are
  dragged, double and right clicks in the build list, both Disband buttons,
  the turns to arrive beside a star, the dark behind questions and boxes,
  SEND COLONY and its two neighbours ask for a planet, VIEW BY sets the most
  population.

The save format is 19 and the network protocol 21: a game over the network
needs the same build on every PC.

## Left

* **With 8.1's battles:** 9.12, 9.13, 9.29, the battle panels of the star
  system screen (9.26), the battle keys (9.22), the battle cursors and the one
  for picking a planet to attack (9.28), a station's icon in the force list
  (9.14).
* **Small:** a few panels that slide open in a fifth of a second (9.43; the
  original's way is `0x735830` and `0x735ea0`), next turn's research estimate
  29 of 7,931 short (9.32), three small mismatches with saves (9.92's plan),
  unnamed `.shp` numbers (9.34).
* **For cthis:** row 9.67's choices (`docs/design/internet-play.md`).
* Sections 10 and 11 wait until the port matches the original (cthis, U-18).

## For the next QA

Not tried by hand: Shift with MARK OBSOLETE; Ctrl for a move off the lanes;
double and right clicks in the build list; a system ship's Disband on the
star system's FORCES tab; the edge scroll and the cursors. Nobody has listened
to the battle, bombardment and ambassador sounds.
