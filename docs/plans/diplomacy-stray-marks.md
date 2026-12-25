# Plan: stray marks in diplomacy messages (row 8.4)

Source: QA copy B (2026-12-25), build af87294, two players. A gift's message
read 'ambassador, ponders . ". We desire to exchange items with us"'. In
`wsDiploMatic` `OPQUOT` is `. "` and `WE1` is `. We `; the data alone cannot
show whether the original joins them.

## What the original does (read in the program, not seen on screen)

It joins them. The strings' loader, the lookup, the generator and the text box
each pass the characters on as they are; the steps and addresses are in
[diplomacy.md](../reverse-engineering/diplomacy.md), "The ambassador's words",
5. The space before the stop is the format's own `SPACE`. The marks come from
rows 1 to 8 of the 80 `Proposal Formats`.

The port does the same: 8,000 messages of each of eight kinds, made from the
original's sheets, show the marks in proposals, gifts, demands and exchanges at
the rate the rows give (one in ten), and never in the two declarations tried.
No declaration or reply format uses the pieces.

## Steps

1. Trace loader, lookup, generator and text box. Done.
2. Compare with the port's words from the original's sheets. Done: no
   difference, so the rule stays "keep the original's marks".
3. Two tests: made-up pieces are joined as written; the original's own sheets
   give QA's sentence.
4. Notes: bug 117 in `original-bugs.md`, `diplomacy.md`, row 8.4, `handoff.md`.
5. PR; merge once Windows and Linux pass.
