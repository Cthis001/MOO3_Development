# FLEETS sorted by Size (row 8.7), 2026-12-31

QA on the turn-217 KLACKON save, build af8b3b25: sorted by Size the
original's FLEETS list shows the system fleets first, 6 ships to 27, then
the Detach task forces. The port's ran the other way round. The other five
sorts agreed.

## Plan

1. Read the original's comparison for Size (`0x513a10`) in the machine
   code, not only in Ghidra's C, which leaves out which line is which.
2. See what a second choice of Size does, and who else calls it.
3. Turn the port's order round, test it, and compare the turn-217 save
   with QA's picture.

## Found

* **Size goes smallest first** (`0x513b9f`). A system counts as its ships
  less 100,000,000, so systems come before every task force. Our notes had
  it as "largest first".
* **A second choice of Size changes nothing.** The comparison knows no
  direction, so QA's picture is not of a second click.
* **No other list uses this comparison.** The ship list beside it has its
  own (`0x513790`), and the port had two of its five sorts the wrong way
  round: Size is small hulls first, and Number of Ships is the most first.
  Its equals now come out by the original's sort as well, from the order of
  the designs.

## Result

On the turn-217 save the rows that show are QA's picture of the original row
for row, systems with as many ships included: Reserves, Drakka 6, Jobe 7,
Solocka 7, Bleoberis 8, Tegmine 8, Que 8, Enzu 12, Voross 27, `10  I.F. Det`.
The client's tests pass with the game's files. The ship list's two sorts were
read in the code only; there is no picture of the original's to set them
against. Drawing only, no new protocol number.
