# Plan: the even battle at Ching on turns 92 and 93 (row 9.99)

Left by [five battles of the long game](long-game-battles.md): empires 6 and 7 meet at Ching with even forces. In the original's
saves 6 wins on both turns, in the port 7 did with every dice.

## Steps

1. Compare what goes into the battle: ships, designs, damage, missions, sides, planets.
2. Compare how it runs: record it in both.
3. Play both turns again and again in the original, from copies of its saves, with other dice (the three seeds in the save).
4. Fix the rule that differs, or write down that the original's result was chance.

## What it was

**Turn 93: a rule, now ported.** With ten other dice the original wins this battle for 6 only when Ching I finishes its missile ship
(`SysLcrIF237`) that turn, before the battles: in 6 of 10, and in the save. The port's never did, in 40 dice.

Ching I had been in revolt the turn before, which destroyed a government area with the system's seat and its Decomposition Centers. The
port's viceroy ordered both again at once, and the 66 points they took kept the ship from being finished. The original's cannot:

* What is destroyed is only marked (building `+0x1c`, `+0x1e`; area `+0xc`, `+0xd`) and cleared away as the planet's next turn starts
  (`0x6a5760`). The computers give their orders before that.
* Whether a planet has a building (`0x6a33a0`), or a region (`0x6c0490`), is asked of the list without looking at the mark. So it is
  not offered.
* A destroyed area still takes its room (region slot `0x7c`), counts as one of its kind for the governor's goals (slot `0x80`) and
  brings its jobs. It counts as no built area (slot `0xc4`) and takes no building (slot `0xc8`).
* A seat in it does not count (`0x669940` leaves out what is marked). With no seat and an area of the kind still counted, the seat's
  worth no longer goes to the government area goal.

In the port: `planet_buildings::Ruin`, `Planet::ruins`, `with_ruins`; a loaded save brings its own (`original::ruins`).
`PastRules::ruins_go_at_once` keeps the old rule. Protocol 117.

With 40 dice the port's Ching I now finishes the ship in 30, and 6 wins those (0 before). In the original 6 of 10, and the save.

**Turn 92: the original's result is rare, and the port could not reach it.** Played on from its own save with 35 other dice the original
gives the save's own result once, and empire 6 holds out in 3 of 35; in the port in 0 of 100. How a side decides whether to break off
(`0x5445d0`, `0x5423f0`) differed in two ways, seen by reading the battle's own clock out of the running original:

* The first decision comes as the battle starts, not five seconds in. The timer starts at 0 (`0x543320`) by a clock that is long past five
  seconds then.
* The damage each side can do counts the fighters in flight. They are task forces of their own with an estimate of their own. At Ching
  empire 6 does 7.9 a second without them against 85.5, and 54.7 with them: it stays while they live.

In the port: `Watch::by_all`; `PastRules::retreats_by_ships` keeps the old rule. Protocol 117 too.

| How 6 comes out of turn 92 | Original, 35 dice | Port before, 100 | Port now, 40 |
|---|---|---|---|
| Two ships get away, the system's own is lost | 25 | 99 | 21 |
| One gets away | 4 | 1 | 16 |
| All three lost | 3 | 0 | 3 |
| None lost, 6 keeps the field | 3 | 0 | 0 |

Turn 93 is unchanged by it: 6 wins 30 of 40.

**Checked in other battles.** The port's sums at Ching are the original's to a tenth (54.6 against 54.7), and once the fighters are gone 6
leaves 30 to 45 seconds in, in both. On turns 48, 60 and 81 of the long game a lone ship that meets a fleet is told to go at 0 seconds in 10 of 16 of
the original's battles and at 4 to 6 in the other 6. A turn played later in the same run has its battle clock past five seconds as well.

**The parity floor "battle ships" of the long game** falls from 137.9 to 135.3 of 178 with it, so it is set anew. The fall is in a few battles
(48 at star 81, 55 at 33, 60 at 41, 81 at 21, 93 at 33) where the game's own save has the lone ship lost and one that leaves at once lives. Played
again from the save before, the original has it live on turn 48 in 4 of 4, as the port now does in 9 of 12 and did in 1 of 6: the save is one throw of
the dice.

## Left

* **6 keeps the field on turn 92** in 3 of 35 in the original, once exactly as in its save, and never yet in the port. It is always the
  same way: two of 6's task forces leave at the start, and about 65 seconds in 7's force stops where it is, its targets gone, without
  going for the third, until the battle ends at about 310 seconds. Why it stops there and not in the other 23 or so was not looked into
  (`tSCAI_DestroyEverythingActionGoal` slot 6, `0x544340`, hands out the targets).
* One ship gets away in 16 of 40 in the port, 4 of 35 in the original.

