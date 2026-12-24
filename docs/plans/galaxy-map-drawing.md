# Plan: the galaxy map's drawing as the original's (row 9.27, QA copy B section 3)

Goal: at turn 200 of the KLACKON save, the port's galaxy map draws the same
lanes, stars, nebulae, fleets and star popup as the original. Not in this
plan: the FLEETS tab's ship counts (another thread), the top bar's figures,
Master's Notes, the right-click menus.

| | Gap (QA, main 345925b) | How it is settled |
|---|---|---|
| A | A web of thin gray lines, one light blue for every lane; the original has white and blue-violet lanes and one long green line | Trace which lanes `0x5688c0` draws and each one's colour |
| B | A thick route line always on (Drakka to Pinell) | Trace when a route is drawn |
| C | Every star of a colour has one size; a neutron star is twice too small | Trace the star's size and its use of the star's height |
| D | Nebulae about 5 times too small in area, dim; stars inside do not turn pink | Trace the projection and the blending |
| E | No Trghugu fleet at Pinell, one at Voross the original lacks; icons lower right, no arrows | Trace the visibility rule and the icon's place |
| F | Star popup under the stats strip, over the menu bar and through the tabs | Draw it over the strip, cut at the menu bar and at the tabs |
| G | Names 15 percent small, no faint dust | Follows from the trace of the name style; the dust code exists already (`dust.rs`) |

## Steps

1. Trace the original's drawing on cthis's PC (decompiled output stays there).
2. Write each rule in `docs/reverse-engineering/ui-layouts.md` before the code.
3. Fix A to G, one commit each, with a test for every rule that has numbers.
4. Take the same view from the port (KLACKON turn 200) and set it beside
   `qaB_3_map.png`; list what still differs.
5. `driver.sh check`; plan row, original-bugs if any, `handoff.md`; PR; merge
   once Windows and Linux pass.

## Outcome

(Filled in at the end.)
