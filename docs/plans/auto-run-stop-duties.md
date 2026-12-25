# Plan: Ctrl+2 takes the computer's duties off the task forces

Stopped with Ctrl+2, auto-run left the player's task forces with the duties the
computer gave them. When auto-run reaches its turn they were cleared already
(`Command::HandOver`).

1. Confirm in the original that a stop goes the same way as reaching the turn.
2. A failing test: a scout the computer sent exploring, auto-run stopped while a
   turn is played and between two.
3. An order of the player's that ends every such duty and nothing else, given as
   the first of the turn that opens after the stop, and shown at once.
4. The next `PROTOCOL` and its kept save. No `PastRules` entry: the order is new, so
   no older save holds it.
5. The running client on cthis's PC, then merge on green.

## In the original

* `0x4d22e0` sets `0x9eba3e`; the next frame of `0x4d0440` makes the turn that opened
  the auto-run turn (`0x9d942c`), and the same steps follow as when auto-run
  reaches it: both cleared, order 100, then `0x624460`.
* `0x624460` gives order 73 with mission -1 to each task force whose duty is not 1
  (settle). One in retreat takes none (`0x49be50`). Routes stay.
* After a load nothing calls it: a save made during auto-run keeps the duties.

## In the port

`Command::EndDuties`, given by `Session::end_duties`. It waits with the turn's other
orders, so a save made before END TURN holds it.
