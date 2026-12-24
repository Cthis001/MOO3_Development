# Plan of execution: the planet's build list as the original's (row 9.24)

Source: cthis's comparison on the turn-200 KLACKON game. The port's
ITEMIZED BUILD LIST offered buildings a planet already had or had queued,
the Planets list's arrows did nothing, a queue entry could only be taken out
with SCRAP ITEM, and ground units had other names than the original's.

**Cause of the first.** The list kept every building `building_item` accepts,
which only asks for a place, and a planet building always has one. The
original's filter is `0x666020`; the port had copies of it in the local
defence and in the governor, not in the list.

1. **One filter.** `planet_buildings::takes` is `0x666020`. The governor's
   pick, the local defence and the build list (`GameState::building_offers`,
   on the planet as this turn's orders leave it) all use it. Order 61 stays
   as it is. Tests: the rule by itself, and Achird I on the turn-200 save.
2. **Arrows.** The two arrows of the Planets list's Build Queue details open
   the planet's military and planetary build lists (`0x4ca4e0`). A click
   elsewhere on the line only picks it.
3. **Double click.** On a queue entry it does what SCRAP ITEM does
   (`0x7336d0`, `0x5756d0`, `0x5750e0`). A single click still picks or moves.
4. **Ground units.** Names from the units' technologies in the game's
   strings, and their descriptions; the list in the original's map order.
5. **Check.** Screenshots of the turn-200 save, equal turn hashes before and
   after, fmt, clippy, all tests.

Not in scope: the other planet panels (another thread's).
