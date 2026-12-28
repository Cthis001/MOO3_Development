# Plan: AUTO-BUILD starts from the size picked (part of row 8.7)

AUTO-BUILD moves a design that does not fit up to the smallest hull that holds it, and the
size box names that hull (bug 185, cthis's choice). The box then stayed there for the next
mission: on QA's Trilarian turn 41 save a system ship that fits a Frigate (183/185) came out
as a Light Cruiser, only because a colony ship had been moved up before it.

## Steps

1. The panel remembers the size it moved up from. The next AUTO-BUILD starts from that one
   and moves up only when that does not fit (`NewDesign::moved`).
2. A size picked in the box, the same one too, is the player's own and is kept.
3. It holds through CONFIRM DESIGN, after which the next design starts from the one just
   confirmed. Opening the tab anew starts from the last design's size, as the original does.
4. Test on a real new game. Client only: no turn rule, order, protocol or save change.
