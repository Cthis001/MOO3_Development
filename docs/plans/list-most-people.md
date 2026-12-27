# Plan: the Planets list's most people on a save just loaded (row 7.14)

Evidence: QA copy A, port build 7c3575b, KLACKON turn 200 save, no turn played.
On 110 listed planets the maximum differs, all but three of them shared by
several peoples. The original's figure does not change with VIEW BY, the port's
did. After one turn the port agreed.

| Step | What | Done when |
|---|---|---|
| A | Find in the program what the list's figure goes by before a turn is played | rule written with addresses |
| B | Compare the rule with all of QA's planets, then a test and the fix | every planet matches |
| C | Look for turn rules that read the wrong figure on the first turn | listed, or none |
| D | fmt, clippy, tests, docs, merge on green | merged |

## Outcome (2026-12-27)

* **A.** A region remembers its own people's limit once it is asked for them.
  The list first asks each planet who most of its people are (`0x6958a0`), and
  that question asks every region. The port took a loaded save's regions as not
  asked yet. See [`population.md`](../reverse-engineering/population.md), "The
  cache".
* A second rule came out of the last three planets: an empty region counts the
  **viewer's** technologies in the moons' shares, not the owner's.
* **B.** 110 of 110 match. Seven more change that QA did not list: Apollyon I
  32, Irra I 31, Irra II 143, Talitha V 39, Gacrux II 20, Suud I 12, Suud IV 54.
* **C.** None. Only what the screens show used the loaded save's rule; the turn
  always goes by each region's own people. No new network protocol.
