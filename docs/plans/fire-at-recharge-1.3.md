# Plan: weapons fire as soon as they have recharged in 1.3 (row 10.6)

cthis's choice (2026-12-27), not parity. In the original a shooter fires every 1.5 seconds, 0 to 5 tenths either way, whatever
is ready then (`0x54e730`, [combat-and-columns.md](../reverse-engineering/combat-and-columns.md)). In a game of 1.3 each weapon
fires as soon as it has recharged. A game of the original's keeps the ticks, dice and hashes. Network protocol 171,
`PastRules::fires_on_ticks`, asked by `GameState::firing`.

## The rules

The switch `tactics::Firing` was there since protocol 57. Three things in it did not do what its name says. They change for
`Recharge` alone; `Ticks` draws the same dice as before.

1. **When a shooter fires next**: the earliest of every weapon's own moment, and `LOOK_AGAIN` (a quarter of a second) from now if
   one is ready and could not fire, being out of its reach or its target out of sight. Before, one gun out of reach held up the
   others by up to a quarter of a second each time.
   A task force or planet with nothing that could ever fire looks every 1.5 seconds, as the original's does.
2. **The first shot** comes with the first target. The original's waits for the shooter's tick.
3. **Fighters** fire at their own weapon's delay once near enough. Those of one kind launched together still fire together, as they fly and recharge
   alike. In a watched battle one not yet near looks every quarter of a second, not every hundredth.

## Left as they are

* How often a target is chosen (`LOOK_PLAYED`, `LOOK_UNPLAYED`: 1 and 5 seconds), and that the first look finds nothing. So a battle still opens with
  a wait: this is the choice of a target, not a weapon's charge.
* Detection, the lists of who is after whom, the ways, and what a weapon's `FireDlay` is.
* Balance. It is tested once for rows 10.6, 10.8, 10.11 and 10.35 together. The figures below are for that.

## Steps

1. On the build before: what a 1.3 game full of battles comes to, guns, racks and fighters, one battle led by a person. Kept in the test.
2. Tests that fail, then the rule.
3. Protocol 171, one `PastRules` entry, `rules-171*.moo3save`, the lines of `past-battles.txt` and `past-ruins.txt`.
4. Whether a save can hold half a battle.
5. Push, report. Then measure (`tests/recharge_battles.rs`) and write the figures here. Plan rows, notes, handoff.

## A save made during a battle

No save holds half a battle, so none needs to remember the rule it began by (read in the code, 2027-01-01).

* A turn is played whole before the Combat Scheduler opens, every battle ceded, and only then saved by itself (`Session::finish_turn`,
  `moo3-client/src/session.rs`; `App::poll_turn`, `main.rs`). Watching a battle or giving an order plays the whole turn again from its start
  with that order added, and puts the result in the save's last turn in place of the one before (`Session::finish_replay`).
* While the scheduler, a battle or the later phases are up, a save is the same: the turn as it came out by the orders so far.
* Loading plays that turn to its end by the rules it was saved under, and the game opens on the next turn. The battles are not
  offered again: `Session::can_replay` needs a turn played since the load, and a loaded game has none (`App::open_save` sets `came_from` alone).
* In a network game the turn goes into the record once all battles are over (`Session::recorded`). When the host is lost before,
  the game goes back to before the turn with its orders waiting (`Session::not_played`). Saved and loaded in a later build, the
  turn is played anew, battles from their first second, by that build's rule.
* A player who comes back is sent the turns played (`Resync`, `Door`) and plays them by the rules found for each. Only a build of
  the same protocol can join, so nobody fights the turn under way by another rule.

The test `a_game_of_1_3_with_battles_on_ticks_loads` has a battle that a person leads.

## Figures

To come.
