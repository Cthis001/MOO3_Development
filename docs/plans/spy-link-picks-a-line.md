# Which spy a SitRep's link picks

QA watched bug 197 (KLACKON, turn 201): after the link to the new spy Mr. Boom, LIST OF
SPIES has the first line picked, not none. Row 7.14.

1. Read again what the link's number is (`0x5876b0`, the spy's `+0x0`) and what sets it
   (`0x68a050`).
2. The port: a new spy's link gives 0, any other the spy's place in the office, and LIST OF
   SPIES picks the line of that number. Bug 197 rewritten.
3. Tests, the notes, `handoff.md`, a pull request.
