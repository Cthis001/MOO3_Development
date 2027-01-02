# The planet screen's two classifications on a loaded save (row 7.14)

On the original's save of turn 217 of the long KLACKON game, just loaded and no turn played, 4 of 14 planets showed
another classification in the port than in the original, the same on every load.

## Plan of execution

1. For the 14 planets set side by side the value the save holds (`+0x168`), the value worked out anew, the border, the
   capital's system and both programs' classes.
2. Read in the original's code which of the two values the classes go by, and whether a load works it out anew.
3. A test that fails without the fix, then the fix; a test on the real save with all 14 planets.
4. Compare played turns before and after the fix, by today's rules and by older ones.
5. Tests, documents, plan row, handoff, pull request.

## What was found, 2027-01-01

| Planet | Value in the save | Worked out anew | Original | Port before |
|---|---|---|---|---|
| **Achird I** | 249 | 251 | Frontier, Mineral Rich | Secondary, Mineral Rich |
| Achird II | 225 | 227 | Frontier, Low Biodiversity | the same |
| Achird III | 116 | 115 | Starving, Frontier | the same |
| **Achird IV** | 266 | 244 | Starving, Secondary | Starving, Frontier |
| Achird V | 126 | 127 | Frontier, Low Biodiversity | the same |
| **Achird VI** | 265 | 244 | Starving, Secondary | Starving, Frontier |
| Bleoberis I | 128 | 130 | Frontier, Small | the same |
| Bleoberis II | 295 | 297 | Secondary, High Biodiversity | the same |
| **Bleoberis III** | 250 | 251 | Frontier, Green Ring | Secondary, Green Ring |
| Drakka III | 156 | 157 | Frontier, Low Biodiversity | the same |
| Drakka IV | 136 | 137 | Frontier, Yellow Ring | the same |
| Drakka V | 238 | 239 | Frontier, High Biodiversity | the same |
| Enzu I | 285 | 286 | Secondary, High Biodiversity | the same |
| Enzu II | 163 | 164 | Frontier, Mineral Rich | the same |

All 14 are on a border and outside the capital's system, so each is Frontier up to a value of 250 and Secondary above
it. Only the four in bold have their two values on different sides of 250.

**The cause.** The classes go by the value the planet's last turn left, before its people grew and moved. In the
original the Frontier test (`0x6a6420`) and the limits of 451 and 667 in the classifier (`0x6a6620`) read planet `+0x168`
and work nothing out. Three instructions in the program write that field by its place in the planet: two set it to 0
(`0x69365a`, `0x6a2b55`), the third ends the routine that works it out (`0x6a7a1d`, in `0x6a79e0`). That routine is asked
for (slot `0x458`) in the planet turn (`0x69912f`) and after a conquest (`0x595cec`), not by a load; the third call of a
slot with that number (`0x421286`) is on an empire. The port worked the value out anew each time the screen asked.

**The fix.** `GameState::planet_classes` takes the value kept (`Standing::worth`), and works one out only where none is.

**The screen only.** `planet_class` is asked by the client alone. The classes a planet keeps, which its development plans go by,
are set in the turn straight after the value is kept, so they were right already: one turn from this save 457 of 458
planets have the pair of the original's next save. Two turns from it come out exactly the same before and after the fix, by
today's rules and by five sets of older ones. So no network protocol and no older saves are touched. One small way
into play: picking the game's own class in the drop-down sends the class shown there, and the next planet turn sets it anew.

**Tests.** `a_planets_class_goes_by_the_worth_its_last_turn_kept` (`moo3-sim/tests/systems.rs`, runs everywhere) and
`planet_class_save.rs`, all 14 planets, which needs the install and the save (`MOO3_INSTALL_DIR`, `MOO3_KL217_SAVE`).

## Turn 15, 2027-01-02

QA, the original's save of turn 15 of an EOLADI game: Cephee II, the splinter colony beside their home planet, reads New and
Secondary in the original and Core and Green Ring in the port. Everything else on its screen is the same.

**The cause.** A planet is new for 15 turns from the turn in colony `+0x78`. In the saves of turns 10, 11 and 15 that is 1 for
Cephee II, and the pair kept on turns 10 and 11 is New and Secondary. On the save of turn 15 the original's counter is at 15, so 14
turns have passed and the planet is still new. The port asked with the counter as it is while the next turn is played, 16. So every new, newly
conquered or revolted planet lost the word one turn early on the screen, on a loaded save and in a game played on. Other
species matched because a capital is never New, and notes turn 0.

**The fix.** `GameState::planet_class`, which only the screen asks, goes by the save's own turn. The turn itself still uses its
counter and comes out as before, so there is no network protocol.

**Test.** `a_planet_shows_as_new_as_long_as_its_turns_keep_it_new` (`moo3-sim/tests/systems.rs`): what is shown and what is kept
change together, after turn 15. It failed before the fix, on turn 15 only.
