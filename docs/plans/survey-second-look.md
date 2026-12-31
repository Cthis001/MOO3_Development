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
* **B.** It does not. The original plays each turn from a snapshot that lacks the
  figure (`0x4ac5c0` before `0x4ac530`). In the port the screens keep what they have
  asked, and a test plays the turn with and without a look and compares the games.
* **C.** Alahain-B I reads 66020, then 52488. It also reads 52488 at once when its
  line was in view in the Planets list before. No turn rule changed, so no network
  protocol.

## The window (2026-12-27, later)

QA on build `ff0380a`: the port reads 66020 every time. The same clicks in that build's
window showed it here too. A click lays the screen out before it ends, and the look was
noted only afterwards, so the later figure waited for a layout that never came.

| Step | What | Done when |
|---|---|---|
| E | The look is noted before each layout (`Hud::catch_up`) | a test that lays out once per click passes, and failed before |
| F | QA's clicks in a running window, before and after | first 66020; reopened, and after planet II, 52488 |

Outcome: E and F hold. The window tests pass (112), and in the running window QA's clicks
read 66020, then 52488 on reopening the system and on coming back from planet II.

## Pinell V (2026-12-31)

QA on build `d8dbb9cf`, `pinellv_empty_T207.gam` just loaded: SURVEY of the Trghugu's
Pinell V reads 45 / 66767 in the port and 45 / 69979 in the original.

| Step | What | Done when |
|---|---|---|
| G | Both figures worked out from the save, for both looks | the two figures explained or not |
| H | The same clicks in both running games: SURVEY of Pinell V, FORCES, SURVEY | both looks read in both |

Outcome: no fault, nothing changed. QA's pictures are of different looks.

| Look, after loading | Original | Port (QA's build) |
|---|---|---|
| First | 45 / 69979 | 45 / 69979 |
| After FORCES and back | 45 / 66767 | 45 / 66767 |

The one lived-in region of 11 goes by the player's species on the first look and by its
own Silicoids after it; the ten empty ones are the same in both.
