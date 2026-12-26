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

* Ten gifts on turn 201, all from the player to the Devin (Voross I, IV and V). Each
  planet keeps its turn of settling (72, 39, 43) and has neither mark. It does start at
  the taker's tax rate, as in the port.
* A planet settled from nobody notes the turn, and has neither mark.
* A planet lost to no one keeps its turn.
