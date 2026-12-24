# Plan: planet pictures as the original picks them (row 7.14), 2026-12-24

QA, build f59d17b, turn-200 KLACKON save, Planets tab with Revolt: Chi
Caneri III, Klystron III and Klystron IV are red, pink and teal in the
original, dark green in the port.

## Cause

The save holds each planet's two picture names, and the original draws those,
whatever the climate is now (`0x48e3b0`). The port kept a name only while it
fitted the planet's climate now, else took one by the planet's number. Chi
Caneri III (`PISNSSRed1`, climate now of kind 7) and Klystron III
(`PISNSSGas8`, now kind 10) were terraformed out of their kind without being
rolled again. Klystron IV's names (`PISNSSGree4`, `PIANSSWat4`) do fit, so the
port should already have drawn them: check on screen.

## Steps

1. `PlanetPictures::pick` and `clouds` give the kept name as it is. The list,
   the star system screen, the planet screen, sieges and battles all use them.
2. Roll names again as the original does (`0x6b0d50`, `0x6b0e60`): at each
   move of the climate, when the old climate cut to a whole number and the new
   one rounded are in different cells of the table. The names live in
   `system::Look`; a planet without one gets it at its first move. The dice are
   their own, so no other roll and no state hash changes.
3. Tests first: a kept name of another kind, a reroll, a missed reroll, and
   the three planets on the real save.
4. Check the Planets list and the Klystron system on the real save against
   QA's picture of the original.
5. `ui-layouts.md`, `combat-and-columns.md`, plan row 7.14, handoff; PR.
