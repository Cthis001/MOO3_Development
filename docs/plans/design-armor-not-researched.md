# Plan: the armor Ship Design opens on (row 7.14)

QA (2026-12-28, build 97f82d0d), Evon save of turn 20: "Defense Base" opens on "Titanium"
(10 AU, 100 points, deflection 2.00; ship 308 AU) in the original and on "Titanium Very Light
Armor" (8 AU, 50, 1.00; 305 AU) in the port, though the thickness list has no Very Light.
Trilarian turn 41 (Very Light) and Klackon turn 200 (Light) agree in both.

1. Read how a tab copies the design it opens on (`0x5099a0`).
2. List the thicknesses each save's player knows, and its last design's.
3. Do the same in the port, on both tabs, and picture the three saves.

## Result

| Save | Thicknesses known | Last design's | Opens on |
|---|---|---|---|
| Evon 20 | No Armor, Light | Very Light | none |
| Trilarian 41 | No Armor, Very Light, Light | Very Light | Very Light |
| Klackon 200 | No Armor, Very Light, Light | Light | Light |

The copy keeps a frame part only when the empire's catalog has it. Without a thickness the
class counts in full. Write-up: `reverse-engineering/ui-layouts.md`, "`0x517320`, a tab opened";
bug 208. No turn rule and no computer design changes, so the network protocol stays.
