# Plan: the missing reports are shown in 1.3 (row 10.34)

cthis chose it for 1.3 on 2026-12-31: [original-bugs.md](../original-bugs.md) rows 22, 51, 89, 94, 105 and 127. A game of the original's
keeps all six: the same lines, in the same order and words.

## What changes in a game of 1.3

1. **An outpost landed, settlers turned away by the Guardian, a bill nobody seconded** (22) each have a line in the SitRep. The Guardian's
   comes each turn the ships try, as it does for a planet another empire holds. Whose bill failed this way also hears, as every member, that it failed.
2. **Planetary buildings scrapped** for want of money (51) have the game's own line, `SocialMaintScrap`, which the original never asks for.
3. **A proposal passed** (94) tells every member, with what it does. Laws have the game's own lines already.
4. **The nine filters hide events too** (89). Events have no colour box of their own, so one shows while any of the Red, Yellow and
   Green boxes is checked and, if it belongs to a group such as Espionage, that group's box is too. With every box clear the list is empty.
   As for the other reports, a turn whose every line is hidden doesn't open the SitRep.
5. **The planet screen** (105) shows the people lost to starvation in the line the original leaves at 0, and Growth without them. The net
   change is as before. In the original hunger only makes Growth negative.
6. **A law's panel** (127) ends in what the law does in 1.3, in numbers ([senate-laws-1.3.md](senate-laws-1.3.md)). Where part of a law does
   nothing, it says so.

Each new line has the colour, filter group and picture of its nearest neighbour in the game's table: an outpost's those of a colony ship
that landed, the Guardian's of a planet already settled, an unseconded bill's of a failed one, a proposal's of a law passed.

## Only screens: no protocol number

Reports are what a turn says. They are in no save, hash or message: each machine makes them as it plays the turn. So are the starved
(`TurnReport::starved`), which the turn worked out already and only summed up. No rule, die or order changes. Older 1.3 games show all of it from their next
turn, and for the last turn when loaded. The SitRep of an older 1.3 game may word a line otherwise than before, as its place in the list picks the wording.

All ask `GameState::edition`, never the player's setting.

## Every text we write

To change one, change it here and in `crates/moo3-client/src/missing_words.rs`; a test holds the two together.
`%Value1%` is the planet or the bill, as the game names it.

| Where | Text |
|---|---|
| SitRep: an outpost landed | Our outpost ship has landed. We now have an outpost on %Value1%. |
| SitRep: settlers turned away by the Guardian | Our ships could not settle %Value1%. The planet belongs to the Guardian, who lets nobody land. |
| SitRep: our bill was not seconded | No member of the Orion Senate seconded our bill, so there will be no vote on it: %Value1%. |
| SitRep: planetary buildings scrapped (only if the game's own text is missing) | %Value1% could not pay for the upkeep of its planetary buildings. Some of them have been scrapped. |
| SitRep, proposal passed: Senate membership | The Orion Senate has passed a proposal: %Value1%. The empire now has a seat in the Senate. |
| SitRep, proposal passed: Commendation | The Orion Senate has passed a proposal: %Value1%. Every punishment the Senate had laid on the empire is lifted. |
| SitRep, proposal passed: Condemnation | The Orion Senate has passed a proposal: %Value1%. It is a rebuke and brings no punishment. |
| SitRep, proposal passed: Economic sanctions | The Orion Senate has passed a proposal: %Value1%. The empire's seat now counts for only half in the Senate's trade. |
| SitRep, proposal passed: Economic embargo | The Orion Senate has passed a proposal: %Value1%. The empire's seat no longer counts in the Senate's trade. |
| SitRep, proposal passed: Diplomatic isolation | The Orion Senate has passed a proposal: %Value1%. The members are called on to have no dealings with the empire. |
| SitRep, proposal passed: Expulsion | The Orion Senate has passed a proposal: %Value1%. The empire has lost its seat in the Senate. |
| SitRep, proposal passed: Limited war | The Orion Senate has passed a proposal: %Value1%. The members are called on to wage a limited war on the empire. |
| SitRep, proposal passed: Total war | The Orion Senate has passed a proposal: %Value1%. The empire has no seat in the Senate any more, and the members are called on to wage total war on it. |
| SitRep, proposal passed: End of sanctions | The Orion Senate has passed a proposal: %Value1%. The Senate's sanctions against the empire have ended. |
| SitRep, proposal passed: End of the embargo | The Orion Senate has passed a proposal: %Value1%. The Senate's embargo against the empire has been eased to sanctions. |
| SitRep, proposal passed: End of a limited war | The Orion Senate has passed a proposal: %Value1%. The Senate no longer calls for a limited war on the empire. |
| SitRep, proposal passed: End of a total war | The Orion Senate has passed a proposal: %Value1%. The Senate no longer calls for total war on the empire. |
| SitRep, proposal passed: Membership reduced (the game's tables have no such bill) | The Orion Senate has passed a proposal: %Value1%. The empire has lost its seat in the Senate. |
| SitRep, proposal passed: End of that reduction (no such bill either) | The Orion Senate has passed a proposal: %Value1%. The empire's place in the Senate has been raised again. |
| Law 1, Senate Peace Accord | Each turn, every two members move a step further from going to war with each other. |
| Law 2, Anti-cloning Initiative | The members' populations grow 20% more slowly. |
| Law 3, Spaceport Taxation | Meant to make the members' spaceports 10% more efficient. It has no effect yet, as the efficiency of spaceports does not count. |
| Law 4, Senate Audit | The members' Heavy Foot of Government rises by 0.3. |
| Law 5, Senate Research Program | The members' rare minerals are worth 30% more. Their research capacity falls by 25%. |
| Law 6, Holiday Declaration | The members' industry capacity falls by 1%. Unrest on their planets falls by 5%. |
| Law 7, Recycling Initiative | The members' people pollute 15% less, and what they scrap pays back 15% more. The upkeep of their planets costs 2% more. |
| Law 8, Farming Subsidies | The members' farming efficiency rises by 1, and their rare foods are worth 5% more. Planet and system taxes bring in 2% less. |
| Law 9, Mining Subsidies | The members' mining efficiency rises by 1, and their rare minerals are worth 5% more. Planet and system taxes bring in 2% less. |
| Law 10, Standardized Working Hours | The members' industry efficiency rises by 2. Unrest on their planets falls by 3 points. Cleaning up pollution costs 15% more. |
| Law 11, Natural Preservation | Terraforming costs the members 20% more. |
| Law 12, Travel and Tourism | The members' recreation efficiency rises by 2. The upkeep of their ships costs 10% more. |
| Law 13, Research Subsidies | The members' research efficiency rises by 1. Planet and system taxes bring in 2% less. |
| Law 14, Humane Labor Law | The members' research projects are 5 points likelier to run over, and 5 points less likely to gain by it. Oppression has no cost of its own, so the lower cost changes nothing. |
| Law 15, Orion Summit Meeting | Relations between every two members rise by 10 at once. |
| Law 16, Homeland Defense Bill | The upkeep of the members' ships costs 20% less. Oppression has no cost of its own, so the higher cost changes nothing. |
| Law 17, Forced Labor Reparations | Each member pays 500 AU, once. |
| Law 18, Anti-Spying Initiative | The members' defense against foreign spies rises by 2. Training a spy costs them 20% more. |
| Law 19, Weapon Inspections | The members' defense against foreign spies falls by 2. Oppression has no cost of its own, so the higher cost changes nothing. |
| Law 20, Ban on Nuclear Weapons | A member that uses nuclear weapons in a ground battle has 7.5 more points of unrest on all its planets for a turn. |
| Law 21, Ban on Biological Weapons | A member that uses biological weapons in a ground battle has 7.5 more points of unrest on all its planets for a turn. |
| Law 22, Ban on Chemical Weapons | A member that uses chemical weapons in a ground battle has 7.5 more points of unrest on all its planets for a turn. |
| Law 23, Jump Lane Tracking Law | The members' planets see 50% farther. |
| Law 24, Galactic Relief Fund | Unrest on the members' planets falls by 10 points, and relations between every two members rise by 1 each turn. Planet and system taxes bring in 5% less. |
| Law 25, Database Standardization | The members' Heavy Foot of Government falls by 5%, and their industry efficiency by 2%. Their spaceports are meant to become 5% more efficient, which has no effect yet. |

## Steps

1. Tests first, in both versions: the same turn tells the same but for the new lines and comes out the same; filters; the planet screen; the panel.
2. `moo3-sim`: raise the reports, drop them from an original game as the turn ends; the starved in the turn's report.
3. `moo3-client`: `missing_words.rs`, `sitrep.rs`, the planet screen, the law's panel.
4. Format, Clippy, all tests. The screens need the original's files, which the cloud does not have: looking at them is left to QA.
5. Plan row, bug rows, sitreps.md, ui-layouts.md, senate.md, economy-turn.md, handoff.
