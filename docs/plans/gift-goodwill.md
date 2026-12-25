# Plan: lasting goodwill for given planets and technologies (row 9.65)

Source: the leftover of [`gifted-planet-sitrep.md`](gifted-planet-sitrep.md)
(PR 550). In the original a given planet or technology raises the taker's
`BaseCore` towards the giver; the port did nothing.

## The rule (traced 2026-12-24)

Only the taker's side of the relation changes. No die is drawn for it.

| What | Goodwill | Address |
|---|---|---|
| Planet | `V` = whole part of (people / regions + regions), less what is left of the last planet's: its `V` minus the turns since, when above 0. Can be negative | `0x5b5200` |
| Technology | 2 for each level the taker's field is below the first requirement, 1 when it is not below | `0x5b5320` |

* The side keeps the last planet's `V` (`+8`) and the turns since (`+0xa`,
  counted in the side's turn while `+8` is above 0, `0x5b3cc4`).
* It lasts: `BaseCore` never fades and has no cap of its own. Its readers
  count at most 60.
* It is earned before the thing changes hands, and also when that then fails.
* A gift and an accepted demand earn it. An exchange and what a counter-offer
  adds do not (they pass no relation).

## Steps

1. Failing tests: the two amounts, a second planet soon after, the count of
   turns, the kinds of deal, and a planet given through the turn's orders.
2. `Side` gets the two figures, in the state's hash; the import reads them
   (`field_00[4]`, `[5]`). `exchange::HandOver` says whether it earns goodwill;
   the turn adds it before each item moves.
3. All tests, the soak, and the original-save tests on the PC.
4. Correct `diplomacy.md`, original-bugs row 59, the plan row, the cut sheet;
   `handoff.md`; PR; merge once Windows and Linux pass.

## Outcome (2026-12-24)

Done as above. The state's hash takes in the two new figures, so games saved
by earlier builds stop at their first turn as "another build or other rules".
