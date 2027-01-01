# Plan: Senate laws take effect in 1.3 (row 10.2)

cthis (2026-12-31): fix it for 1.3. In the original a passed law shows its reports and does nothing (original bug 125). A game of
the original's rules must play exactly as before: no other hash, no other dice, older saves load.

## The rule

* **Whom.** At the start of ageing, the step where the original reads the laws (`0x5c2a70`), every empire with a seat (an observer
  too, as there) gets each law in force, unless the law is aimed at it or it ignores the law.
* **How long.** The law's own duration, as now: it acts once for each turn it is in force, from the turn after it passed.
* **Ignoring it.** No effect, good or bad, and the -5 casus belli from every other seated empire each turn, which both versions
  have already. Computer empires never ignore one, as now.
* **Outside the Senate.** Nothing.
* **How much.** The numbers of `OrionSenate.txt`, `Modifiers`. The original meant them to go on the empire's list of event effects
  (`EvEmpMod`), and so they do. That list is filled anew each turn, so the state needs nothing new.

## The 25 laws

"List": the numbers go on the empire's list and rules that exist read them there. Dice are the law's duration in turns.

| # | Law | Turns | What its text promises | In 1.3 |
|---|---|---|---|---|
| 1 | Senate Peace Accord | 3d9 | wars likelier to end, new ones less likely | each member's "this means war" count against each other goes down 1 a turn (**A**) |
| 2 | Anti-cloning Initiative | 25d50 | growth -20% | list |
| 3 | Spaceport Taxation | 25d50 | spaceport income +10% | **nothing yet**: spaceport efficiency never counts (original bug 52), as row 10.2 says |
| 4 | Senate Audit | 5d6 | Heavy Foot +0.3 | list |
| 5 | Senate Research Program | 4d10 | rare minerals' price +30%, research capacity -25% | list |
| 6 | Holiday Declaration | 25d50 | industry capacity -1%, unrest -5% | list |
| 7 | Recycling Initiative | 2d15 | people's pollution -15%, scrap value +15%, upkeep +2% | list |
| 8 | Farming Subsidies | 4d10 | farming +1, rare food +5%, taxes -2% | list |
| 9 | Mining Subsidies | 4d10 | mining +1, rare minerals +5%, taxes -2% | list |
| 10 | Standardized Working Hours | 25d50 | industry +2, cleaning up costs +15%, unrest down | list; the +15% goes on the price of cleaning (**B**) |
| 11 | Natural Preservation | 25d50 | terraforming +20% | list |
| 12 | Travel and Tourism | 5d9 | recreation +2, fleet upkeep +10% | list; upkeep (**C**) |
| 13 | Research Subsidies | 4d10 | research +1, taxes -2% | list |
| 14 | Humane Labor Law | 5d6 | oppression costs -10%, more bad overruns | overruns by the list; the cost: **nothing** (**G**) |
| 15 | Orion Summit Meeting | 1 | relations +10 at once | +10 between every two members who heed it (**D**) |
| 16 | Homeland Defense Bill | 4d12 | fleet upkeep -20%, oppression costs +20% | upkeep (**C**); the cost: **nothing** (**G**) |
| 17 | Forced Labor Reparations | 1 | pay 500 AU once | 500 AU from the treasury, once |
| 18 | Anti-Spying Initiative | 6d4 | spies likelier caught, training them +20% | list |
| 19 | Weapon Inspections | 5d5 | foreign spies get in more easily, oppression costs +15% | 2 off the member's own defence (**E**); the cost: **nothing** (**G**) |
| 20 to 22 | Ban on Nuclear, Biological, Chemical Weapons | 3d20 | unrest from using them +50% | 7.5 points of unrest for a turn after using one (**F**) |
| 23 | Jump Lane Tracking Law | 4d10 | planets see 50% farther along lanes | a planet's whole range x 1.5 |
| 24 | Galactic Relief Fund | 2d6 | taxes -5%, unrest down, relations a little up | list; +1 a turn between every two members who heed it (**D**) |
| 25 | Database Standardization | 25d50 | (Heavy Foot -5%, industry -2%, spaceports +5%) | list; the spaceport part waits as law 3 |

"Taxes" in laws 8, 9, 13 and 24 are the planets' own and the systems' taxes, every turn of the term. The Imperial Tax line of
FINANCES takes no collection multiplier, in the original either, so it doesn't show them
([checked](../handoffs/senate-tax-law-check/handoff.md)).

## Our own choices, easy to change

No number above is made up but the 5 in F. Where the sheet's entry would do nothing, or the reverse of the law's text, the text decides how it counts:

* **A.** On the list, `MeansWar -1` would lower the limit at which computers declare war, so more war. On the count it is what the text says.
* **B.** `PolluCln` is what a unit of money cleans, so x1.15 there would make it cheaper. It goes on the price.
* **C.** No code of the original reads `FltMaint`. It multiplies what the empire pays for its ships, not ground troops nor
  system ships, which planets pay. Only the laws': a technology (x0.75), leaders and governments with that entry stay without effect.
* **D.** The whole number, without the damping messages get, which would make +1 into 0 for most pairs, and +10 into 3. The usual pull back
  to the pair's own level comes the same turn, so +10 may show as 4 to 10.
* **E.** `SpInsert +2` on the list would help the member's own spies. The text speaks of foreign ones, so it is 2 off `SpRepel`.
* **F.** Nothing in the original makes unrest from these weapons, so there is nothing to raise by 50%. A member who uses the banned
  weapon in a ground battle gets 5 points (what the spy mission `CitizenFear` gives) x 1.5, on all its planets, for that turn.
* **G.** Nothing in the original charges for oppression, and no text or table says what it should cost. Left out: it would be a new
  system. The laws' other halves work.

## Steps

1. Tests first: every law in a 1.3 game, none in an original one, ignoring, the one aimed at, observers, save and load.
2. `Senate::law_effects` and the step in `age_galaxy`; `unit_upkeep`, `sight` and the price of cleaning.
3. `PROTOCOL` 147, `PastRules::laws_do_nothing` for 1.3 games begun before, `rules-147.moo3save`, a kept save of a 1.3 game.
4. Hashes of original games against main's; older saves (`MOO3_RE/saves134/go.txt`); `driver.sh parity`; the client's
   `planet_screen` tests; fmt, clippy, tests; a 1.3 game on the real rules until laws have passed and acted.
5. Row 10.2, bug 125, `senate.md`, `save-format.md`, hand-off, pull request, merge.
