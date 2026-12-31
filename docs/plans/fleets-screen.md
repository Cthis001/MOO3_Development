# Execution plan: Shipyards FLEETS screen (plan row 7.10 leftovers)

Goal: the shipyards' FLEETS tab works as the original's does. Scope is
that tab only; save import (why a loaded save shows one Reserves row in
place of four task forces) belongs to another thread.

What the original does (traced this thread, written up in
`docs/reverse-engineering/ui-layouts.md`, "Shipyards FLEETS list"):

* `0x513f70` builds the list: Reserves (ready reserve ships), Delay Box
  (reserve ships still waiting), a System row per star with system
  ships, then the task forces. Each only when it has ships.
* `0x513a10` sorts it: Reserves and Delay Box first, the rest by the Sort
  By drop-down (`FLESO`: Name, Size, Mission, Location, Number of Ships,
  Maintenance Cost; ships and cost largest first, size smallest first,
  corrected in `fleets-by-size.md`).
* `0x515dc0` sets the Show boxes (Reserves, System, Active Task Forces)
  and the two drop-downs (`FLESO`, and `SHISO` for the ship list).
* `0x515a70`, `0x515940`: a picked task force shows DISBAND TASK FORCE
  and SCRAP TASK FORCE, each turning into its Cancel ... Order once
  given. Disband is order 79 (`+0x09`), scrap order 77 (`+0x0a`); one
  clears the other (`0x513390`, `0x5133b0`, `0x513650`).
* At the sector's turn (`0x6c34a0`) a marked task force disbands
  (`0x49c460`) or is scrapped (`0x49a400`): each ship not dead pays its
  price times `ScrapVal` for ships in service (`0x499c40`, `0x4625f0`),
  each unit aboard its price times `ScrapVal` for armies in reserve
  (`0x59f6d0`), and the task force is deleted.

Steps:

1. Sim: `TaskForce::scrapping`; `Command::ScrapTaskForce { on }` (order
   77) and `Command::KeepTaskForce` (order 79 with 0); the turn scraps
   marked task forces next to the disbanding. Tests.
2. Client list: lines Reserves, Delay Box, System (by star), task
   forces; Show boxes by kind, all ticked by default; the Sort By
   drop-down sorting as `0x513a10`; the ship list for any picked line,
   sorted by its own drop-down. Tests.
3. Client buttons: both task force buttons, labels from the pending
   orders (the turn's queued orders over the state's flags), the row's
   status (SCRAP or DISBAND). Drop-downs open a list under the box.
4. `cargo test` and clippy for moo3-sim and moo3-client; build the
   client; screenshot FLEETS on a test game with task forces.
5. Plan row 7.10, `handoff.md`, PR (not merged).
