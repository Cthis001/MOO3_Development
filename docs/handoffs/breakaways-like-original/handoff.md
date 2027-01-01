# Handoff: an empire that breaks away starts as in the original (row 7.4), 2027-01-01

## What this thread did

[Plan](../../plans/breakaways-like-original.md), with what was read in the original. Network protocol 157. Only games of the original's change.

* The troops of an empire that broke away start with the lowest equipment. Only a better technology it finishes itself raises it, and only in
  the table that technology belongs to (`Research::own_gear`, `GameState::found_empire`). A game begun from one of the original's saves takes the
  equipment from the save.
* One that broke away from the New Orions does not know their five Antaran technologies. The projects keep their points, so an Antaran artifact
  finds one all but done.
* Games begun on earlier builds load by `PastRules::breakaways_fully_equipped`. No dice are drawn either way.
* Games of 1.3 are as they were: there troops have what their empire knows. The original's way is
  [bug 234](../../original-bugs.md).

## Good to know

* `own_gear` is there only where it differs from what the empire knows, so the states and hashes of all other games are the same bytes.
* The record is in every save of the original's (`equipment` in `crates/moo3-data/src/gam/players.rs`). In 188 saves 1,924 of 2,019 are
  what the empire knows; the other 95 are all of empires that broke away: Neea, Variaiale, Atirektok, Zadaza, Xlaktapa and Choralax.
* Names in a loaded game are trimmed at the end, those in the save are not. Compare with `trim_end`.

## Left, as a lead

* The Antaran part is read from the code alone. A save of the original's in which an empire broke away from the New Orions would
  show it: its five `AntarX` projects should be in state 0, with their points.
