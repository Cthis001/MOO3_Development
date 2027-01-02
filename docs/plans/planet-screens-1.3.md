# Plan: the planet, system and Planets list screens in 1.3 (row 10.43)

cthis chose it for 1.3 on 2026-12-31: [original-bugs.md](../original-bugs.md) rows 142, 145, 148 to 151, 166, 175, 180, 181, 194 and 223, and
three entries without a number. A game of the original's keeps them all.

## What changes in a game of 1.3

| Bug | In 1.3 |
|---|---|
| 142 | With VIEW BY on Dominant the Terraform Zone sort and Similar Environment go by the species the arrow is for: most of the planet's people, or the viewer's own where nobody lives |
| 145 | Revolt lists planets in revolt (state 4), Unrest those with less unrest (1 to 3), both ticked either |
| 148 | Each government area counts once. Only one of the original's own saves, just loaded, ever counted it twice, and a game begun from one is an Original game, so this shows nowhere yet |
| 149 | EXPENSES has the clean-up a planet starts with once, in Maintenance; the Pollution line is what the turn's building adds. EXPENSES and ENDING BANK are then what the turn takes |
| 150 | Unemployment, Employment and DEA Productivity are rounded once: 18.37% is 18%, 147.2% is 147% |
| 151 | The shield line says what the shield does in a battle: the share of a hit it stops, and its strength |
| 166 | The Planets list rounds the tax rate as the planet's own screen does. So it does the spending shares, and so does the star system screen's ECONOMICS |
| 175 | Production and Research Points are worked out again whatever closes ECONOMICS |
| 180 | A PLANETARY BASES text with another under it is drawn smaller when it would run onto it |
| 181 | "Total Army Strength" adds up what the units are worth, as the Combat Scheduler does |
| 194 | A planet just conquered shows its regions' unrest at once, on every screen, and its system's tax counts it |
| 223 | The estimate beside the treasury and the budget count the planets the empire holds now. **Second pull request**, for the turn uses it |
| "Opening a planet's screen again" | No order changes as a screen opens: a slider moved stays the person's |
| "A click on the star system screen's ECONOMICS panel" | It stays where it is; dragged away it goes inside the map as before, and it can go back to where it began |
| "A press on the scroll track" | The list goes a page and the panel stays, in FORCES and the fleets panel alike |

## Choices made

* **Other empires' planets** still pass Revolt and Unrest, as in the original. The filters go by the planet, not by who holds it.
* **The militia is not in "Total Army Strength"**: it stands up only for a battle. So the Scheduler can show more for a planet that defends itself.
* **The spending shares** (not in any bug row) round alike too, because the row asks that the screens agree.
* A base's text alone, or the last of two, keeps its size and runs on into the empty room under it, where it hides nothing.

## Two pull requests

1. All but 223: what the screens show, and which of two existing orders a slider gives. No protocol number, no `PastRules` entry.
2. 223: the budget is in the turn. Protocol 178, one `PastRules` field, a new kept save.

## Steps

1. `moo3-sim`, figures only the screens read: `GameState::areas_counted`, `unrest_shown`, `homeworld::tax_income_at`,
   `spending::planet_spending`, `ground::army_on`.
2. `moo3-client`: `main_screen.rs`, `planet_screen`, `session.rs`, `panel_drag.rs`, `View::fitted` in `screen.rs`.
3. Tests in both versions with made-up rules, so that they run without the original's files.
4. Format, Clippy, all tests. Plan row, bug rows, ui-layouts.md, handoff. Pull request 1.
5. Pull request 2 as a draft; its long checks run on the Windows PC.

## Part 2: bug 223

* `GameState::taxed_product` adds up the planets held now in 1.3. An empire's budget, its bankruptcy warning, its finance adviser and the
  estimate ask it. Diplomacy still goes by last turn's figure (`gross_product`): the bug is about the empire's own money.
* An empire that has just broken away can spend by what its planet made at once, and not a turn later.
* `GameState::standing_taxes`: last turn's taxes, as in the original, until the planets held are no longer those that paid them. Then it is what
  the empire's rate brings from those held. The budget, the estimate beside the treasury and the finance adviser ask it.
* The LEDGER on the finance screen keeps what really came in, so its taxes do not change.
* A planet won counts at once, with what it last made under its old owner.
* `PastRules::budgets_count_lost_planets`, for games of 1.3 only, so it goes into `PastRules::in_a_turn`.
* Tests: `budgets_of_1_3_count_the_planets_held` (moo3-sim), `the_estimate_keeps_the_taxes_of_a_lost_planet` (moo3-client) and
  `a_game_of_1_3_with_budgets_counting_lost_planets_loads` (moo3-net).
