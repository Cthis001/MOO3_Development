# Plan: when CONFIRM DESIGN is grey (part of row 8.7)

QA, KLACKON turn 200 save, SHIP DESIGN with Starship, Battle Cruiser and Planet
Destroyer picked and no AUTO-BUILD: capacity 814/574 in red in both games. The button was
grey in the original and lit in the port. After AUTO-BUILD both were lit.

## Found

Capacity greys nothing in the original's code, and overfull designs had been seen with the
button lit. What can leave it grey is going from one open item panel straight to
another: the second notes that the button is grey and leaves it so once shut. The size,
class and mission boxes do not light it; AUTO-BUILD does. Traced in `ui-layouts.md`,
"Ship Design: the item panels (8.7)".

## Steps

1. `NewDesign::confirm_stuck`: set when a panel is opened from another, cleared
   whenever the design is shown whole (`NewDesign::show_whole`).
2. The button is drawn grey and takes no press while it is set.
3. A test of both ways, and pictures on the KLACKON save.
4. QA repeats its steps in the original. Done: it had gone from panel to panel before
   it saw the grey button, and without that the button is lit at 814/574.

No turn rule, order or save changes, so the protocol number stays.
