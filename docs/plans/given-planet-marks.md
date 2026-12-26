# Plan: a planet given to another empire keeps its marks (part of row 7.14)

Left over from [`conquered-planet-import.md`](conquered-planet-import.md): a planet given
to an empire showed as Newly Conquered in the port. The original does not mark it.

## Steps

1. Look through the original's saves for planets that went from one empire to another.
2. Read which steps of the original write the turn and the marks (colony `+0x78`,
   `+0x7a`, `+0x7b`).
3. Mark only planets settled or conquered on the ground; keep the older rule for older
   saves (network protocol 53, `PastRules::gifts_count_as_conquests`, a kept save).
4. Tests; the whole test suite, `driver.sh parity` and the tests on the original's saves.
5. Write up, handoff, merge on green Windows and Linux.

## What the saves hold

Set against each other, turn by turn: the four sets of KLACKON saves in the project's
files (turns 201 to 209; given planets, dice, colonies, the Devin's relations).

* Ten gifts sent on turn 200 (the giver's in save 201, the taker's in 202), all from the
  player to the Devin (Voross I, IV and V). Each
  planet keeps its turn of settling (72, 39, 43) and has neither mark. It does start at
  the taker's tax rate, as in the port.
* A planet settled from nobody notes the turn, and has neither mark.
* A planet lost to no one keeps its turn.
* Two planets that went over in a revolt (the long run, Ching orbits 2 and 5, Aequaanor to
  Neea, turns 67 and 69) note that turn and have neither mark. That they were revolts is
  inferred from their regions' unrest.
* No kept save has a planet given away while marked conquered, a bankruptcy, or a revolt
  that founds an empire.

## What the program does (read 2026-12-26)

| A planet | Turn `+0x78` | Acquired `+0x7a` | Conquered `+0x7b` | Where |
|---|---|---|---|---|
| conquered on the ground | this turn | 0 | 1 | `0x69ca13` |
| settled from nobody | this turn | 0 | 0 | `0x69d0b4` |
| breaking away in a revolt | this turn | 0 | 0 | `0x69d565`, before the heir is looked for |
| lost for too few people | kept | 0 | 0 | `0x69cded` |
| given or exchanged (`0x69d840`) | kept | kept | kept | nothing writes them |
| of a bankrupt empire (`0x675e50`) | kept | kept | kept | nothing writes them |

All of the first four are in the ownership check (`0x69c8b0`). Otherwise only the colony's
constructor (`0x6923c0`) and the load (`0x60a0c0`) write them. A planet given away soon after
it was conquered therefore stays Newly Conquered for its new owner.
