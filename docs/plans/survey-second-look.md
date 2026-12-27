# Plan: SURVEY's second look on a save just loaded (row 7.14)

Evidence: QA, 2026-12-27, KLACKON turn 200 save just loaded, no turn played, the
same on two loads. SURVEY of Alahain-B I (the Muror's) shows 66020 in the original
the first time and 52488 every time after. The port stays at 66020 until a turn is
played.

| Step | What | Done when |
|---|---|---|
| A | Read in the program what makes a second look, and what else asks | rule written with addresses |
| B | Find out if a look reaches the turn | written down |
| C | The port shows both figures, with nothing of it in the game's state | tests on the save pass |
| D | fmt, clippy, tests, docs, merge on green | merged |

## Outcome (2026-12-27)

* **A.** SURVEY asks for the limit and only then who lives there, which makes the
  regions remember their own people's limit. The Planets list asks as a line comes
  into view. See [`population.md`](../reverse-engineering/population.md), "The cache".
* **B.** In the original a look can reach the first turn after loading, on planets
  nobody owns, through what the computer players think a colony there is worth. In
  the port it cannot: the screens keep what they have asked, and a test plays the
  turn with and without a look and compares the games.
* **C.** Alahain-B I reads 66020, then 52488. It also reads 52488 at once when its
  line was in view in the Planets list before. No turn rule changed, so no network
  protocol.
