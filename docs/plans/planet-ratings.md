# Plan: planet fertility and mineral ratings, and the VIEW BY sort (row 7.14)

Evidence: QA on build e9b1307, KLACKON turn 200, Planets tab beside the
original.

## Gaps

| Planet | Original | Port |
|---|---|---|
| Alsafi II, Alula I, minerals | Poor | Average |
| Chi Caneri III | Barren, Rich | Hard Scrabble, Very Rich |
| Klystron II | Subsistence, Very Poor | Hard Scrabble, Poor |
| Klystron III | Toxic, Average | Hostile, Rich |
| Klystron IV | Barren, Average | Barren, Rich |

* Two specials stand in the other order.
* Size, then Fertility, by Humanoid: other rows first (original: Awenn III,
  Shedir IV, Urna VI, Dolz II).
* Research expected next turn: 7,931 against 7,902.

## Steps

| Step | What | Done when |
|---|---|---|
| A | Read the list's code for others' planets (`0x4c9e70`), the sort (`0x4cd940`), the specials (`0x4ca660`) | rules written down with addresses |
| B | Set the save's own fields beside what QA saw | the rule gives every row above |
| C | Failing tests, then the fix | tests pass |
| D | Check on the turn-200 save with the install on the PC | rows agree |
| E | Research figure: same cause or a note | written |
| F | `ui-layouts.md`, plan row, handoff in `docs/handoffs/planet-ratings/` | merged |
