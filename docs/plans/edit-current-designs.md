# A design is edited from CURRENT DESIGNS (row 8.7)

The original lets a player change a design picked on SHIPYARDS > SHIP DESIGN > CURRENT
DESIGNS and confirm it. The port only shows it: +, -, REMOVE ITEM, the four item panels and
CONFIRM DESIGN are dead there. What the original does, with addresses, goes in
[ui-layouts.md](../reverse-engineering/ui-layouts.md), "Ship Design: editing on CURRENT
DESIGNS (8.7)".

## Steps (tests first)

1. **Read the original**: what a pick copies, what lights CONFIRM DESIGN, what CONFIRM does
   with the old design, what is asked on leaving, what the list picks afterwards. Watch it in
   a running copy.
2. **One work design for both tabs** (`NewDesign::draft`), as in the original. Picking a
   design, a filter, Hide Obsolete and MARK OBSOLETE copy the picked one into it. The copies
   CURRENT DESIGNS kept of its own (its NAME box, its picked part, the last design shown) go.
3. **Parts and panels**: +, -, REMOVE ITEM and WEAPONS, ENGINES, DEFENSE and SPECIALS work on
   it. An open panel greys Hide Obsolete, MARK OBSOLETE and the NEW DESIGN tab.
4. **CONFIRM DESIGN** is lit once a part was changed, and adds a new design under the name in
   the NAME box; the list is built again and its first design picked.
5. **DISCARD CHANGES?** for NEW DESIGN, CURRENT DESIGNS and CLOSE; not for another design.
6. **Check** in a client window against the original's pictures, over END TURN, and that ships
   already queued or flying keep their design. `driver.sh parity`.
7. `ui-layouts.md`, `original-bugs.md`, row 8.7, `handoff.md`; one PR.

The order is `AddDesign`, which there is already: no turn rule, save or network protocol
changes.
