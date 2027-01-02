# Handoff: the planet, system and Planets list screens in 1.3 (row 10.43), 2027-01-02

## What this thread did

[Plan](../../plans/planet-screens-1.3.md), with a table of what each bug does now. Part 1 is the client only: no protocol number, no `PastRules` entry, no
new kept save. A game of the original's keeps all of it: rows 142, 145, 148 to 151, 166, 175, 180, 181 and 194, and the three entries without a number.

* **Figures**: EXPENSES counts the first clean-up once, per cents are rounded once and alike on all three screens, "Total Army Strength"
  is a strength, the shield line has the battle's figures.
* **The Planets list**: Dominant means the planet's own people everywhere, and Revolt and Unrest are two filters.
* **Controls**: a slider moved stays the person's when the planet is opened again, and ECONOMICS, FORCES and the fleets panel stay put.

* **Part 2, the money estimate and the budget** (row 223, protocol 178, `PastRules::budgets_count_lost_planets`): they count the planets
  held now. One that broke away or was taken is out at once, one that was won is in at once. The turn uses it, so it is its own pull request.

## Choices made

* Revolt and Unrest still list other empires' planets.
* "Total Army Strength" leaves the militia out, so the Combat Scheduler can show more for a planet that defends itself.
* The Planets list and the star system screen round the spending shares too, not only the tax rate.

## Checked

Unit tests in both versions with made-up rules. **Not seen on a screen**: the cloud has no original files, so steps 4, 6, 7 and 9 matter most.

## QA, in a 1.3 game and the same in an Original game

Use a late save of each version with several planets. An Original game must do what "Original" says.

1. PLANETS, VIEW BY Dominant, sort by Terraform Zone: in 1.3 the habitability arrows run in order down the list. Tick Similar Environment: no
   planet with a green arrow is missing. Original sorts and filters for your own species. (142)
2. Tick Revolt alone: 1.3 lists only planets in revolt. Unrest alone: only those with unrest and no revolt. Both: both kinds. Original lists the
   same planets for all three. (145)
3. DETAILS Economic: tax rate and the five shares read as on the planet's own screen, and as on the star system screen's ECONOMICS, in 1.3.
   Original can be one less, as 18% beside 19%. (166)
4. A planet's ECONOMICS on one with pollution and something being built: note the bank, EXPENSES, INCOME and ENDING BANK, change nothing and
   END TURN. In 1.3 the Pollution line is smaller than in Original by the clean-up it starts with, and EXPENSES are what was paid. Income can differ, as
   what the planet makes does. (149)
5. DEMOGRAPHIC INFO: Unemployment and Employment never pass 100% together in 1.3. DEA Productivity is one less than Original's where the
   part is under a half. (150)
6. MILITARY INFO on a planet with troops: "Total Army Strength" is larger than the number of units in 1.3, and is what the Combat
   Scheduler shows for an army that lands. With a planetary shield the line no longer says "100% / Strength: 0". (181, 151)
7. MILITARY INFO on a planet with two or three kinds of bases: no text lies on the next in 1.3, and all can be read. (180)
8. ECONOMICS, move Military and Research, then open MILITARY INFO and close it: Production and Research Points have changed in 1.3. Original
   keeps the old ones. (175)
9. Move a planet's military slider, leave the planet, open it again, END TURN twice: the slider stays in 1.3. In Original the viceroy
   can take it back (Achird I from 9% to 4% in the KLACKON save). Try it with the next-planet arrow, with the encyclopedia and from the star system screen too.
10. Star system screen: click the ground of ECONOMICS: it does not move in 1.3, and 3 pixels left in Original. Drag it away and back. FORCES
    with a long list, and the fleets panel on the map: click the bar above and below the thumb: the list goes a page and the panel
    stays in 1.3.
11. Conquer a planet: on the next turn it reads Unrest and not Subjugated in 1.3, on its own screen and on PLANETS. (194)
12. Lose a planet (a revolt, or give one away by a treaty) and look at the figure beside the treasury on the turn after. In 1.3 it has
    no taxes of that planet, and the budget sliders' top is lower by them. Original shows both as if the planet were still there, for one
    turn. The LEDGER's taxes are the same in both: that money did come in. Winning a planet raises both at once in 1.3. (223)
13. Two players over a network in 1.3, each with sliders moved and planets opened again: no desync.

## Left, as leads

* The top bar's average unrest goes by the same states, so it changes too on the turn a planet is won.
* What the threads before this one list under "Left" stands.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* A figure only the screens read may ask the edition without a protocol number. Look for its callers in `moo3-sim` first.
* `View::fitted` takes `name@x,y`, the rect's own place, not just its name.
