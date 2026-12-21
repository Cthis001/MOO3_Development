# Handoff: Shipyards SHIP DESIGN tabs and FLEETS tab (8.7), 2026-12-21

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in one place,
[`docs/project-plan.md`](docs/project-plan.md) (row 8.7). Previous
handoffs: Resolving Remaining Space Combats and Planets screen A to D
(8.1, 8.2, 7.10), `git show 27c7266:handoff.md`; battle staging,
`git show 3d01db2:handoff.md`; star panel (8.3), `git show 3cb03f9:handoff.md`.

## What this thread did

One PR from branch `claude/shipyards-tabs-87`, not merged (merging needs
cthis's yes). No player build. Plan: `docs/plans/8.7-shipyards.md`. Exe
trace: `docs/reverse-engineering/ui-layouts.md`, "Shipyards: the design
tabs and FLEETS, traced again (8.7)".

- **SHIP DESIGN opens on NEW DESIGN.** `0x90b084` starts at 1 and 1 is
  NEW DESIGN (`0x5179f0` sets it and fills the NEW DESIGN page with
  `0x517320`); PR 462 read it the other way round. NEW DESIGN starts as a
  copy of the empire's last design with a generated name (`SysCorOut077`).
- **Both tabs' lower panes as the original.** The part list is the
  original's bucket (`0x5094c0`): armour line, then `NN name`, at most
  24 lines. CURRENT DESIGNS picks a design and its armour line, shows the
  Size/Class/Mission/Cost/speed lines (`0x5006a0`), CLEAR QUEUED, and greys
  CONFIRM.
- **Shared code, same commit:** a picked part is lit and greys +, - and
  REMOVE by its kind (`0x516630`); the size and mission ALL filters and
  Hide Obsolete work; MARK OBSOLETE queues the new order
  `Command::SetDesignObsolete` (tag 95; the AI's command `0x51`); the
  capacity reads `used / capacity - 1` as the original (bug 91 in
  `docs/original-bugs.md`).
- **FLEETS tab:** the first line is picked when none is (`0x515440`), so
  the ship list fills; costs are cut to whole numbers (fx_to_int); ship
  rows of obsolete designs say OBSOLETE in red (`SDSRPLIO`); a ship row
  click picks it; the six ship buttons show for the Reserves and system
  lines only (`0x515a70`; none for the Delay Box).

Screenshots of the turn-100 save (`MOO3_RE\longrun\AutoSave_00100.gam`),
before and after: `C:\Users\c_thi\MOO3_RE\shipyards87\` (`before_*`,
`afterB_*` after the design tabs, `afterC_*` after FLEETS; `shots.sh`
takes them). Originals: `docs/Screenshot Audit/Project Screenshots/Shipyard Button/`.

## Left for the next thread (row 8.7)

- **The six ship buttons** (Scrap Ship, Scrap Design, Scrap Obsolete,
  Cancel One, Cancel Design, Cancel All) stay greyed: in the original they
  only mark counts in the client (`0x512a00` to `0x512a60`, "SCRAP: n")
  sent with the turn, and the sim has no per-ship scrap order yet (see the
  8.9 gap orders 56, 76, 84).
- **No OBSOLETE marks in the turn-100 save:** the port does not read a
  design's obsolete flag from the original's saves, so the original's red
  OBSOLETE rows (its Fleets_reserves screenshot) do not show until a
  design is marked in the port.
- **SELECTED ITEM INFORMATION** is empty: the original fills it from
  description templates (`0x500b80`, `0x516290`), not ported.
- The Stealth filter box (stays ALL), MARK OBSOLETE with Shift (`+0x114`),
  and a size or class change keeping the draft's parts.

## Checks

`driver.sh check` with `MOO3_INSTALL_DIR`: see the PR. Save-gated
`moo3-sim/tests/original.rs` failures come from overwritten autosaves and
are known; not chased.
