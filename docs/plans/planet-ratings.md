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

## Outcome (2026-12-24)

* The ratings go by each region's own people, not by one species for the whole
  planet, and the list's minerals word is an average too. That also decided the
  sort: the port rated every region for the Humanoid. No planet was wrongly
  listed. Rules in [`ui-layouts.md`](../reverse-engineering/ui-layouts.md),
  "Fertility and minerals words".
* On the turn-200 save every word and the four sorted rows above agree
  (`ratings_match_the_original_on_the_turn_200_save`, with the install).
* Planet pictures were not looked at: QA gave no pair to compare.

**Research expected next turn** has another cause. The estimate now takes the
planets in the order the empire gained them, as `0x6774c0` does: 7,919, of
which the planets 3,896, additional research 3,363 and carried points 660. The
original's 7,931 is 12 more. The last planet's place can make 2 at most. Best
lead, not proven: the additional research money. The save holds 3,882, the port
sets 3,942 again after loading, and 3,966 would give 7,931, that is about
12,000 AU more available (slot 349, `0x677d10`, by its first term, slot 272).
The original's Finance screen on this save would settle it: 3,966 or 3,942.
