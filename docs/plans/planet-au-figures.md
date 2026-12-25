# Plan: the Planets list's AU, unrest and queue lines, and gifts from planets (row 9.65)

Goal: the INFORMATION list shows the original's AU, Unrest and second queue
line for the KLACKON game's turn 200, and the gifts planets send to the
empire match the original's as far as a traced cause allows. The ledger's
boxes, thousands separators, AU units and the top bar's short numbers are
out of scope.

1. Dump the money figures of the four Achird planets from the save.
2. Trace the three lines and the gift in the exe (`0x4c9e70`, `0x4c9a70`,
   `0x4ca950`, `0x6993b0`).
3. Replay turns 196 to 200, each from its save with no orders, and set each
   planet's gift, switch, balance and income against the next save, the
   person's empire and the computers' apart (`planet_money` in
   `crates/moo3-sim/tests/autosave_compare.rs`, ignored by default).
4. Fix only traced causes: who collects a system's tax, and last turn's
   ledger, both read from the save.
5. Failing tests, then the three lines in `planet_line`.
6. Screenshots before and after; fmt, clippy, tests, the save-gated tests
   against main's, one soak.
7. Write-ups, the plan row, `handoff.md`.

## Result

KLACKON's 43 planets, port against save (the port plays one turn from each
save; computers' gifts were right on all but one planet, before and after):

| Turn | Gifts before | Gifts after | Save | Income off, before | Income off, after |
|---|---|---|---|---|---|
| 196 to 197 | 138,253 | 38,818 | 23,614 | 26,169 | 4,363 |
| 197 to 198 | 118,384 | 24,810 | 20,148 | 32,853 | 8,655 |
| 198 to 199 | 130,227 | 31,464 | 20,523 | 31,073 | 7,051 |
| 199 to 200 | 147,849 | 42,414 | 22,896 | 33,167 | 9,309 |

"Income off" adds up each planet's miss.

## Part 2: closer gifts

1. The top bar's estimate leaves the gifts out, as empire slot `0x468` does.
2. The Heavy Foot of Government counts the systems in the empire's list, and
   the senate's laws give nothing (original bug 125).
3. Forced labourers count in the government, military and recreation areas'
   pushes, and are those of before the turn's forced labour.
4. The spending figures clean up at the planet's own modifiers.

Each had a failing test first. After all four:

| Turn | Gifts | Save | Gift misses | Income misses |
|---|---|---|---|---|
| 196 to 197 | 36,097 | 23,614 | 13,467 | 3,019 |
| 197 to 198 | 25,974 | 20,148 | 17,342 | 5,325 |
| 198 to 199 | 31,808 | 20,523 | 12,287 | 2,972 |
| 199 to 200 | 30,468 | 22,896 | 9,422 | 2,776 |

After step 2 alone the gifts of turn 199 to 200 went up (42,414 to 47,857):
the too low upkeep had hidden part of the low incomes. The computers' planet
incomes there miss by 36,988 in all (167,063 at the end of part 1).

What is left is mostly the forced labour's dice. Of KLACKON's planet turns
where labourers, areas and buildings agree with the save, 24 of 37 have the
exact gross product; where the labourers differ, 16 of 132, and those hold
80% of the misses. The misses still lean low (the product is 1% to 2% under
the save's), which dice alone do not explain; that part is open.
The gift rule keeps ten turns of income back, so it multiplies each miss.

Tried and left out: the finance adviser's clean-up (`finance_ai.rs`) at the
planet's own modifiers. On the early saves it made the unrest item exact on
54 of 76 empire turns (56 without) and the grants on 33 (34).

## Part 3: planets' products leaning low

Planets whose labourers, areas and buildings agree with the save were set
beside it figure by figure. Infrastructure was short, by the same factor on
every planet of a system, in systems off-road from an empire's capital. The
original's capital pushes along every link; the port used star lanes only.

| Turn | Gifts | Save | Gift misses | Income misses | Product, port to save |
|---|---|---|---|---|---|
| 196 to 197 | 27,130 | 23,614 | 7,952 | 2,243 | 429,827 to 431,743 |
| 197 to 198 | 19,085 | 20,148 | 11,731 | 4,358 | 482,944 to 480,370 |
| 198 to 199 | 22,910 | 20,523 | 5,829 | 2,376 | 488,068 to 488,278 |
| 199 to 200 | 24,917 | 22,896 | 6,593 | 1,850 | 494,155 to 495,234 |

KLACKON's product no longer leans low. The computers' is still about 1%
under the save's.

Then the build queues, against the saves:

* Military Grants (item 1) were paid and built nothing. Now they buy points
  for the military queues (`0x633990`): 2,567,504 points against 2,560,359
  in the saves; without them 5.1% short.
* A queue's need is capped at its money (`0x69a72f`). KLACKON's planetary
  queues agree in 46 of 78 cases (37 before); Achird II's Mass Synthesizer
  shows the original's 1 turn.
* The cap alone made three computer budgets worse (treasury 11 to 9 of 76).
  Cause: the finance adviser did not see the governors' building orders of
  the same turn. With them, and the clean-up at the planet's own modifiers:

| Compare, of 76 empire turns | Main | Now |
|---|---|---|
| Treasury | 11 | 21 |
| Grants to planets | 34 | 43 |
| Military grants | 28 | 40 |
| Research | 33 | 43 |
| Unrest money | 56 | 57 |
| Region unrest | 35 | 41 |

## Part 4: the computers' products (2026-12-24)

Two causes, both in the port's rules rather than its sums:

* Forced labour generators gave most empires nothing (`forced-labour.md`).
* Research ran after production, on the turn's own points (`research.md`,
  "When"). The one odd turn (197 to 198, one empire 8.5% low) was a
  technology whose effect counted a turn late.

| Turn | Computers' products before | Now |
|---|---|---|
| 196 to 197 | 0.9942 | 0.9976 |
| 197 to 198 | 0.9859 | 0.9979 |
| 198 to 199 | 0.9934 | 0.9983 |
| 199 to 200 | 0.9949 | 0.9987 |
