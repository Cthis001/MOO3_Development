# Star names after contact is lost (row 7.14)

## Question

QA, build af87294, a PSILON game: on turn 102 "we've lost contact with the
Ithalk Empire", and the names of Megrez, Khumba and Eider left the map. Megrez
opened as only its class. The names came back with contact on turn 115. Does the
original do this?

## Steps

1. Trace what sets a star's name flag on the map, what clears it, and what the
   star's marker, panel and system screen ask.
2. Trace what losing contact changes, and when the map is made again.
3. Load QA's saves of turns 101, 102 and 115 and list, for each star, whether it
   is explored, who holds it, and whether the port names it.
4. Fix the port only if it differs.

## Outcome (2026-12-25): the port is right, no code changed

* The original names a star the player has explored, or one where an empire in
  contact holds a planet (`0x565380`). Both are asked again each time the map is
  made, which every new turn does. Losing contact sets the level that the second
  question reads to 0 (`0x5b1c20`). Details: "Which stars the map names" in
  [`ui-layouts.md`](../reverse-engineering/ui-layouts.md).
* In QA's saves:

| Star | Explored | Holder | 101 | 102 | 115 |
|---|---|---|---|---|---|
| Megrez, Khumba, Eider | no | Ithalk | named | not named | named |
| Skirnir, Ector | yes | nobody | named | named | named |
| Hydrae | yes | the player | named | named | named |

* The marker's words for Megrez on turn 102 are "A1 V (White Dwarf)"; in QA's
  picture the edge of the window cuts off the start.

This is read in the program. Nobody has seen the original lose contact: no pair
in its saves of turns 30 to 100 does.
