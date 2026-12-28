# Plan: late turns and memory in big games

Rows 7.3 and 9.70 of [`project-plan.md`](../project-plan.md). A long test on build 50ea47ca (galaxy G,
Cluster, Huge, 250 stars, seed 7, 17 computer empires and the New Orions, on the original's files) took
0.3 s of processor time a turn on turns 1 to 25 and 12.4 s on turns 327 to 351, and grew from 37 MB to
708 MB. Every result must stay the same, bit for bit, and no protocol or save changes.

## Steps

1. Play main's game once to turn 351 as the reference: the hash and the count of random numbers of every
   turn, the time and the memory, and the state every 25 turns to start a measurement from.
2. Sample where the processor time goes near turns 125, 175, 250 and 325, and count what each part of the
   state takes.
3. Memory: end the full copies of the game that each computer player makes to work out its orders, and
   store ship designs in less room.
4. Time: take the largest causes in turn, measuring again after each round. Only how a figure is worked
   out changes, never the figure or the order of the dice.
5. Play all 351 turns again and compare every turn with the reference. Compare other galaxies and seeds
   too. Load saves written by main. Run the whole test suite, the parity floors and the soaks.
6. Notes, plan row, handoff, pull request.

## What came out

All 351 turns have the hash and the count of random numbers they had on main (d1100ee9), and the stored
states taken from both runs are the same, byte for byte. Processor time and memory, on a PC that was also
building other things:

| Turns | Processor time a turn, before | After | Committed memory, before | After |
|---|---|---|---|---|
| 1 to 25 | 0.34 s | 0.22 s | 172 MB | 70 MB |
| 101 to 125 | 1.92 s | 1.50 s | 384 MB | 191 MB |
| 201 to 225 | 7.19 s | 4.02 s | 748 MB | 501 MB |
| 301 to 325 | 13.89 s | 6.26 s | 1296 MB | 594 MB |
| 326 to 350 | 15.05 s | 6.43 s | 1428 MB | 807 MB |

The whole game took 1116 s of processor time instead of 2090 s. Memory is the most the process had asked for
by the end of those turns.

* **Memory.** Every computer player worked out its orders on a full copy of the game, up to 17 at once. The
  star systems, the ships, the task forces and each design's combat figures are now shared until a copy
  changes them (`shared::Shared`). A ship design's parts were each as large as the largest kind of part
  (about 400 bytes); the large kinds are boxed.
* **Time.** The largest causes were the same question asked over and over, each time from all ships (128,000
  by turn 350, half of them long gone) or all of a planet's buildings: where colony ships stand and who guards
  a system (`ai::settle`), a region's jobs for every group of migrants, local defence's colony ships, the value
  of planets in an exchange, the Guardian's systems, and where areas would go for every building on offer. Each
  is now worked out once. Points shared among a planet's queues go out in whole rounds.

What is left is spread thin: computing area sites, the battles, moving people and the planets' ledgers are each
5 to 13 percent. The list of ships keeps every ship ever lost, as their numbers are their places in it; dropping
them would change saves and the state hash.
