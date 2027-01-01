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

For the one balance test of rows 10.6, 10.8, 10.11 and 10.35. Nothing was changed for balance. Measured 2027-01-01 with
`crates/moo3-sim/tests/recharge_battles.rs`, both sides by 1.3's rules, the same saves and dice. "Chance" is the ticks once more on other dice.
"Guns only" is recharge for guns and racks with fighters still on ticks, from a scratch copy that is not in the repository.

**In short:** the rule makes no difference to who wins that can be told from chance. Battles are about 4% shorter and have about 5% more volleys.
In fleet battles with missiles or fighters the defenders lose a little more (27% of their ships, against 24% and 22% by the ticks on
two sets of dice), which may be chance too.

### Battles of the long game

One turn from each of its saves that has a next one (71 files), with 12 dice. Battles called off and ships that met nobody are left out, which leaves about 130 a die.
The attacker is the side that did not hold its place as the battle began.

| | Ticks | Recharge | Guns only | Chance |
|---|---|---|---|---|
| Battles | 1,565 | 1,559 | 1,566 | 1,567 |
| Won by attacker, defender, nobody | 1,153, 383, 29 | 1,160, 370, 29 | 1,160, 376, 30 | 1,149, 392, 26 |
| End otherwise than by the ticks | | 25 of 1,558 | 16 of 1,563 | 22 of 1,506 |
| of these won by the other side | | 19 | 11 | 13 |
| Length, mean and median (s) | 26.9, 16.6 | 25.9, 16.6 | 26.3, 16.5 | 26.8, 16.6 |
| Out of time | 4 | 4 | 5 | 2 |
| Ships lost, attackers and defenders | 1,187 + 675 | 1,192 + 705 | 1,173 + 668 | 1,205 + 650 |
| Share lost | 10.9%, 22.6% | 10.9%, 23.6% | 10.7%, 22.3% | 11.0%, 21.4% |
| Ships lost in all | 1,862 (13.4%) | 1,897 (13.7%) | 1,841 (13.2%) | 1,855 (13.3%) |
| Ships that retreated | 213 + 262 | 196 + 257 | 229 + 268 | 207 + 260 |
| Planets beaten, bases lost | 22, 24 | 23, 25 | 26, 28 | 23, 23 |
| Volleys | 171,106 | 179,189 | 176,121 | 166,811 |

By kind of battle:

| | | Ticks | Recharge | Guns only | Chance |
|---|---|---|---|---|---|
| Fleet against fleet, guns | battles | 208 | 208 | 208 | 206 |
| | won by attacker, defender, nobody | 119, 77, 12 | 120, 76, 12 | 120, 76, 12 | 118, 76, 12 |
| | end otherwise | | 3 | 3 | 5 |
| | mean length (s) | 31.9 | 30.9 | 30.9 | 32.7 |
| | share lost | 5.1%, 20.5% | 5.6%, 21.1% | 5.6%, 21.1% | 5.0%, 19.9% |
| | volleys | 11,437 | 12,458 | 12,458 | 11,566 |
| Fleet against fleet, with missiles or fighters | battles | 362 | 362 | 362 | 362 |
| | won by attacker, defender, nobody | 223, 129, 10 | 234, 118, 10 | 224, 127, 11 | 218, 136, 8 |
| | end otherwise | | 17 | 9 | 15 |
| | mean length (s) | 38.3 | 36.5 | 37.2 | 37.4 |
| | share lost | 10.6%, 23.9% | 10.0%, 27.0% | 11.2%, 23.8% | 10.4%, 21.6% |
| | volleys | 49,462 | 54,907 | 53,366 | 47,437 |
| Fleet against planet, guns | battles | 248 | 242 | 249 | 251 |
| | won by attacker, defender, nobody | 217, 24, 7 | 211, 24, 7 | 218, 24, 7 | 221, 24, 6 |
| | end otherwise | | 0 | 0 | 0 |
| | mean length (s) | 21.1 | 20.5 | 20.3 | 21.0 |
| | share lost | 18.4%, 28.7% | 18.5%, 26.5% | 18.3%, 26.5% | 18.4%, 27.1% |
| | volleys | 48,402 | 48,373 | 48,373 | 48,831 |
| Fleet against planet, with missiles or fighters | battles | 747 | 747 | 747 | 748 |
| | won by attacker, defender, nobody | 594, 153, 0 | 595, 152, 0 | 598, 149, 0 | 592, 156, 0 |
| | end otherwise | | 5 | 4 | 2 |
| | mean length (s) | 22.0 | 21.2 | 21.8 | 21.9 |
| | share lost | 10.4%, 19.3% | 10.5%, 19.6% | 9.9%, 19.5% | 10.7%, 19.4% |
| | volleys | 61,805 | 63,451 | 61,924 | 58,977 |

### Battles somebody is in

From the save of turn 202 (`qaB_landing_orig_t202`), 12 dice each. At Pinell the person attacks a planet with 57 ships, at Tania their 10 ships
and a planet with 4 bases are attacked by 180. The attacker won all of them, each way.

| | Ticks | Recharge | Guns only | Chance |
|---|---|---|---|---|
| Pinell, led, no orders: mean length (s) | 48.2 | 43.6 | 47.0 | 50.1 |
| ships lost | 0 | 0 | 0 | 0 |
| Pinell, watched: mean length (s) | 34.5 | 32.2 | not measured | 35.0 |
| ships lost | 0 | 0 | | 0 |
| Tania, led, no orders: mean length (s) | 67.7 | 65.2 | 81.9 | 64.9 |
| ships lost a battle, attackers and defenders | 1.0 + 10 | 0.3 + 10 | 0.3 + 10 | 0.9 + 10 |
| Tania, watched: mean length (s) | 60.5 | 56.7 | not measured | 57.3 |
| ships lost a battle, attackers and defenders | 9.7 + 10 | 3.8 + 10 | | 10.3 + 10 |

At Tania, watched, the 180 attackers lose fewer ships at recharge. That is the one clear difference. A likely reason, not looked into, is that the
stronger side's fire silences the weaker sooner. The longer battles of "guns only" there rest on 12 dice, one of them decided only after 125 seconds.

### Whole games

24 new games of 1.3 (small cluster, easy, seven computers) to turn 150 each way. Mean a game, give or take one standard error:

| | Ticks | Recharge | Chance |
|---|---|---|---|
| Wars begun | 27.0 (1.8) | 26.6 (2.3) | 24.7 (1.7) |
| Wars over | 21.0 (1.6) | 21.1 (2.1) | 19.2 (1.4) |
| Wars won | 0.1 (0.1) | 0.1 (0.1) | 0.1 (0.1) |
| Planets taken | 0.9 (0.3) | 1.5 (0.6) | 1.0 (0.3) |
| Battles | 270 (22) | 256 (20) | 266 (19) |
| Ships lost in battle | 485 (37) | 443 (31) | 466 (38) |
| Empires dead | 0.2 (0.1) | 0.2 (0.1) | 0.3 (0.1) |

A war is won by the side that took more planets from the other in it, which hardly ever happens by turn 150. So these games say nothing about who
wins wars, only that nothing large changes.

### Time

Alternated, other programs running. In the long game (turns 34 to 100) a turn takes the same: 144 and 152 ms at turn 100, 43 and 43 at turn 34 (least
of 6 each). The turn of the save above, with much larger battles, takes 807 ms against 619 (least of 10), 30% more.

The battles that take longest there, each alone, by the original's version and by 1.3:

| Ships | Ticks | Recharge |
|---|---|---|
| 11 against 164 | 47 ms | 129 ms |
| 10 against 180 | 48 ms | 81 ms |
| 36 against 26 | 60 ms | 70 ms |
| 57 against a planet | 12 ms | 27 ms |

A likely reason, not measured: weapons that are ready and cannot fire ask again every quarter of a second, and no longer at the next tick. `LOOK_AGAIN` in `tactics::again` is the
place to look if it is ever too slow.

### Which weapons gain

None recharges in under 1.5 seconds, so none was held below its own rate for want of ticks. What is gained is the wait for the next tick.

* `FireDlay` of the 24 ship weapons: 2.5 seconds for all but Particle Beam and Death Ray (2), Mauler (4) and Stellar Converter (8). Fighters' weapons: 2.5, the Fighter Death Ray 2.
  Warheads: 45, times 0.1 (anti-missile), 0.5 (rocket), 1, 1.33 (heavy) or 1.66 (torpedo).
* The mount multiplies it: point defense 0.75, light 0.8, heavy 1.2, very heavy 1.4, ultra heavy 1.6, spinal 2.2, improved spinal 3.5, ultra spinal 5; ground batteries 2.5.

How often one fires, worked out for a shooter with a target all the time. A task force that is after one enemy and fires at another too has two shooters and is asked
twice as often, so it gained less:

| Weapon | Recharge (s) | By the ticks (s) | Longer by |
|---|---|---|---|
| Point defense Particle Beam, Death Ray | 1.5 | 2.1 | 41% |
| Point defense, other | 1.875 | 2.7 | 47% |
| Particle Beam, Death Ray | 2 | 2.9 | 44% |
| Most guns and fighters | 2.5 | 3.2 | 26% |
| Heavy | 3 | 3.7 | 23% |
| Very heavy | 3.5 | 4.3 | 23% |
| Mauler, ultra heavy | 4 | 4.7 | 18% |
| Anti-missile warhead | 4.5 | 5.2 | 16% |
| Ground batteries | 6.25 | 7.0 | 13% |
| Stellar Converter | 8 | 8.7 | 9% |
| Rocket | 22.5 | 23.2 | 3% |
| Missile | 45 | 45.7 | 2% |
