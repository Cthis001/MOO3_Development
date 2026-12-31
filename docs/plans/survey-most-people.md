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

## Outcome (2026-12-25)

The likely cause above was only half of it. SURVEY asks for the planet's
**owner**, who is nobody, so the player's technologies count neither on the
planet nor on its moons.

| Planet | Original | Before | Now |
|---|---|---|---|
| Drakka I | 0 / 31029 | 0 / 43420 | 0 / 31029 |
| Drakka II | 0 / 9760 | 0 / 13195 | 0 / 9760 |
| Drakka V | 37833 / 41868 | the same | the same |

* **C.** The table is in [`population.md`](../reverse-engineering/population.md),
  "Who asks, and what the port does".
* **D.** One turn rule changed: growth and migration of regions an empire holds
  on a planet nobody owns leave the holder's `MaxPop` and `MnMaxPop` out of the
  planet's own figure. PR 531's rule still holds for the moons' shares. The
  counts are in `population.md`, "Whose technologies count on a planet nobody
  owns". `original.rs` passes on the five save sets before and after; migration
  marks went from 797 to 798 of 800 (turns 196 to 198) and from 1636 to 1640 of
  1644 (the install's saves).
* **E.** Protocol 36, `PastRules::holders_limits_whole`, `rules-36.moo3save`.
  Every kept save loads.
* Also the planet screen's most people: empty regions go by the player's own
  species, not by the planet's main people.

Not proved, so left as they were: the colony value, an empty region's moons,
whose technologies count where migrants look for a place, and damage to a
region on a planet nobody owns (all in that table). Not watched in the running
original: SURVEY of another empire's planet, of the Guardian's, and any figure
after a turn is played. (Another empire's planet has been watched since:
[`survey-second-look.md`](survey-second-look.md).)
