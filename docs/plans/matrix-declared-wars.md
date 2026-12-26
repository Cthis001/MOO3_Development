# Plan: the FOREIGN MATRIX names only declared wars (part of row 9.57)

QA, KLACKON turn 200: under "Show Empires That", "I am at war with" lists Trghugu in the
original, but Horiririosio and Trghugu in the port. Both draw a red line to Horiririosio.

## Found

| Place | What the original asks | The port before |
|---|---|---|
| Show Empires That (`0x42f350`) | the agreements held (`0x5b2a90`): alliance 22 or 23, pact 21, trade 25 to 30, declaration of war 14; contact alone for "diplomatic contact" | the same, but war by the stance |
| The box from a cell (`0x435d90`) | At War only with a declaration of war held | war by the stance |
| Lines, legend, DIPLOMACY frames, exchange strip (`0x42f1d0`) | At War by the stance or a declaration | the stance alone |

A war that begins with an attack has the stance and no declaration. Those three are all
the callers of the agreement list (`0x5be140`). "I have enforced peace with" is always
empty in the original; the port names them on purpose ([original-bugs.md](../original-bugs.md)).

## Steps

1. Tests for an undeclared war in the list and in the box; see them fail.
2. Ask for the declaration in both, and take either for the lines.
3. Picture the turn 200 save before and after.

No turn rule, order or save changes.
