# Plan of execution: what each DEA makes, and Voross V's production points (row 7.14)

Goal: PLANETARY INFRASTRUCTURE shows beside each DEA what the original shows,
and Voross V's PRODUCTION POINTS and EXPENSES match. Evidence: QA on build
e1541d1, KLACKON turn 200, untouched.

| Voross III, region | Original | Port |
|---|---|---|
| 1 | food +78, +117; port +426 | +37, +46; +335 |
| 2 | minerals +89, +107; +399 | +25, +30; +335 |
| 3 | tubes +27, +27; +365 | +14, +14; +335 |
| 4 | industry +81 -26; government +7% -13; +361 | -13 +40; +7% -7; +335 |
| 5 | minerals +89, +89; +328 | +25, +25; +335 |
| 6 | industry +81 -26; government +29% -13; +298 | not read |

Voross V: production points 941 against 240, expenses 4099 AU against 2281.

1. **Trace** the panel (`0x5815e0`, `0x583430`) and what writes the figures.
2. **DEA lines**: the areas keep what they made ([`Region::kept`]), read from
   the original's saves and written by the turn; the panel shows that.
3. **Voross V**: find which step gives 240, and whether the turn builds by it.
4. **T201**: does production 1238 against 1322 have the same cause?
5. Tests on the real save, `ui-layouts.md`, row 7.14, handoff, one PR.
