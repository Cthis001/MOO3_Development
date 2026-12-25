# Plan: the system survey's most people on a planet nobody owns (rows 7.14, 9.26)

Evidence: QA copy B, section 166, build 0501f88, KLACKON turn 200 save, just
loaded, star system screen, SURVEY.

| Planet | Original | Port |
|---|---|---|
| Drakka I (nobody's, empty) | 0 / 31029 | 0 / 43420 |
| Drakka II (nobody's, empty) | 0 / 9760 | 0 / 13195 |
| Drakka V (the player's) | 37833 / 41868 | the same |

## Where to look first

`system_screen::survey_content` works the figure out by itself
(`RaceInfo::region_limits` with the viewer's `empire_modifiers`), so the
viewer's `MaxPop` technologies count on a planet nobody owns. By
[`population.md`](../reverse-engineering/population.md) they count only on the
Guardian's (owner `0x20`, `0x698f60`), and in the moons' shares. PR 562 gave the
Planets list that rule (`GameState::planet_room`, `migration::room`) and left
this screen, and the turn's rules, alone. A likely cause, to be proved by the
two figures.

## Steps

| Step | What | Done when |
|---|---|---|
| A | Read `0x48ea50`'s call: which slot, which species, which empire asks; for the player's, nobody's and another empire's planets, with and without people | rule written with addresses |
| B | A failing test on the turn-200 save with the three planets above, then the fix. Use the list's function if the original asks the same thing | the three figures match to the last digit |
| C | Every other place that works out a limit on a planet nobody owns: SURVEY's other lines, the planet screen, Send Colony and Send Outpost lists, and the turn's: `PlanetLists::new` with an asker (growth, `homeworld.rs`; migration; damage to regions), `area_sites`, `colony_regions`, the choice of colony targets, governors | a table: place, the original's rule and address, what the port does, same or not |
| D | For each turn rule that differs: prove it on consecutive original saves (`moo3-sim/tests/original.rs` sets) before changing it. PR 531 found that a held region's growth on nobody's planet counts the holder's technologies; that must still hold | a count before and after, none worse |
| E | Only if a turn rule changes: raise `PROTOCOL`, keep the old rule in `PastRules`, write a new kept save (`docs/decisions/save-format.md`, "When a rule changes") | `moo3-net/tests/saves.rs` passes, the earlier kept saves load |
| F | fmt, clippy, tests, picture of Drakka I's SURVEY; docs; handoff | in one PR |
| G | Merge on green Windows and Linux | merged |

If C and D show a turn rule that differs but the saves cannot prove, write it
down here and leave the rule as it is.
