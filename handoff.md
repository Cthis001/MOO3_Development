# Handoff: QA v13's own saves rechecked (7.5, PR 433, 2026-12-19)

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in one place,
[`docs/project-plan.md`](docs/project-plan.md). Older handoffs:
`git show 2d9cd28:handoff.md` (PR 433's first pass on QA v13),
`git show 4daaa90:handoff.md` (7.11, with the note on the local builds),
`git show fbb33bd:handoff.md`.

## What this thread did

QA's own saves for report v13 (`AutoSave_00001.gam`, turn 1, and
`AutoSave_00002.gam`, turn 2) were copied to cthis's PC, in
`MOO3_Development\Saves\qa_saves_v13`. That folder is now in
`.git/info/exclude`: the repo is public and the original's files must
never go in it. Tests do not read it. Copies of the port's screenshots
are in `MOO3_RE/qa13`.

The saves are from the LAN game (header version 2): two people, slot 1
(the Windows host, home Ungal, 6 planets) and slot 2 (the Linux PC,
home Herlen, Herlen I to VIII). QA's original ran on the Linux PC, so it
showed slot 2. The port's `--load` takes the first person (slot 1),
which is why QA saw "Ungal" in the port. QA's "Harian" is Herlen.

Per item of QA v13:

1. **Home system.** Matches. Both people's capitals load as saved
   (Ungal IV for slot 1, Herlen V for slot 2). The port shows slot 1.
   QA needs to compare the same person in both games.
2. **Top bar.** Fixed for food. QA's "research 25 against 24" is the
   food figure. The original rounds each planet's figure and sums them,
   and shows `made / needed` for food and minerals, red when short
   (`0x450220`). The port cut off the fraction (24.8 became 24). It now
   shows `25 / 6` and `18 / 12`, and industry 48. Still differs: the
   estimate is +38 against the original's +36. One turn on, the port's
   treasury is 179 against 177. Not traced yet: it is the adviser's
   spending plan, part of 7.4's economy gaps.
3. **Task forces.** Matches with main. The turn-2 save holds three task
   forces for slot 2 (Colony Task Force and two Scout Task Forces), the
   same three the port forms on load. The original's fourth row,
   "Harian", is the home system's three system ships. They are not a
   task force in the save. Main's FLEETS tab (PR 435) shows them as a
   system line named after the system.
4. **Turn-2 bill.** Import fixed; the bill itself still differs. The
   port loaded no senate bills. The reader also had the two lists
   swapped: the save holds the bills (`+0x18`) and then the laws
   (`+0x24`). Each item names its bill by id at `+0x10` (`SenLaw21`,
   written back to front). `original::senate_bills` now loads both
   lists. The turn-2 save loads with "Ban on Biological Weapons"
   waiting for a second, as the original's report said. When the port
   plays turn 1 itself, its random draw puts forward Senate Mining
   Subsidies instead; that is the port's own random number stream.

The test `saved_bills_and_laws_load` (needs `MOO3_INSTALL_DIR`) checks
every install save's bills and laws. The install's
`SaveGameFiles/LanGame/AutoSave_00002.gam` has the same bill. `gam_dump`
gained `--stars`, `--header`, a holdings line, each capital's food,
minerals and industry with their fractions, and the senate's bills.

## What is next

* PR 433 waits for cthis's OK to merge, once CI is green.
* Letting the person choose which person of a multi-person save to
  play is not done: the port takes the first. The original's LAN load
  gives each machine its own seat. It would make QA's side-by-side
  checks line up.
* The top bar's research (`12 (51)`, `RPCOUNTF`), political points and
  unrest are still not ported (`ui-layouts.md`).
* Plan "Next up" is unchanged: 7.8 (a playable game) first.
