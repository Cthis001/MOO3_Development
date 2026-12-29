# MOO3 rules: manual vs. the shipped game

This document compares the rules in the printed Master of Orion III manual
(October 2002 print) with what the installed game actually ships with
(GOG release, v1.2.5 code patch). Where they disagree, **the game wins**: the
rewrite should copy the game's behaviour, not the manual's.

It is a rules spec for `moo3-sim`. File formats are covered separately in
[`docs/reverse-engineering/`](../reverse-engineering/).

No game file, table or manual page is copied into this repository. Numbers
below are quoted as facts about the original game, with the name of the table
they came from so they can be checked against a player's own install.

## Sources and how to read this

| Tag | Source | Weight |
|---|---|---|
| **Data** | Rule tables in `GameData/Common/Spreadsheets.mob` (a plain ZIP of tab-separated text files, e.g. `TaskForceRules.txt`) | Source of truth for numbers |
| **Strings** | UI text in `GameData/English/wStrings.mob` (UTF-16 text, e.g. `wsStartUpScreens.txt`) | Source of truth for what options exist |
| **Exe** | Strings inside `moo3.exe` | Evidence only (names, not behaviour) |
| **Readme** | `readme.txt` (01/21/03, has a "Manual Errata" section) and `patch_readme.txt` (v1.2 and v1.2.5 change logs) | The developers' own corrections; trusted over the manual, below the data |
| **Manual** | The 2002 PDF manual | Lowest weight |

Each rule gets one status:

* **Agrees**: manual and game match.
* **Differs**: they disagree. Use the game value.
* **Manual only**: the manual states it but nothing in the data or strings
  confirms it. Probably hard-coded in the exe. Needs an in-game test or
  disassembly before we rely on it.
* **Game only**: the game has a rule the manual never mentions.

Note: the manual in the install folder (`Manual.pdf`, 8,538,827 bytes) is not
byte-identical to the copy this comparison used (8,905,629 bytes). Both are
the same 2002 print as far as checked; differences, if any, were not reviewed.

## Biggest disagreements (read this first)

| # | Area | Manual says | Game does | Source |
|---|---|---|---|---|
| 1 | Task force sizes | Detachment 1-2 ... Armada 33-64 ships; "up to 64 ships" per task force | Detachment 1, Squadron 2-4, Flotilla 5-7, Wave 8-10, Pack 11-14, Armada 15-18 | Data `TaskForceRules.txt`, Readme errata |
| 2 | Task force mission ships | At least 50% (rounded up) must be mission ships | Fixed minimums: 1, 1, 2, 3, 4, 6 mission ships by size; also minimum escorts 0, 0, 1, 2, 2, 4 and pickets 0, 0, 0, 1, 1, 2 | Data `TaskForceRules.txt` |
| 3 | Galaxy types | "Three-Arm Galaxy, Large" (~200 stars) | It is "2 Arm Galaxy, Giant" (200 stars, 2 arms) | Data `GalaxyConfigurations.txt`, Strings |
| 4 | Star lane options | Short or Long, and Few/Many/Lots | Seven fixed presets: Short/Medium/Long × Few/Many, plus Long-Lots. There is a Medium length and no Short-Lots | Data, Strings |
| 5 | Difficulty | Easy, Medium, Hard | Easy, Medium, Hard, **Impossible** | Strings `NGDIF`, Data `DifficultyModifiers` |
| 6 | Ship hull names | ...Battle Cruiser, Dread Cruiser, Dreadnought, Battleship, Titan... | ...Battle Cruiser, **Battleship, Dreadnought, Superdreadnought**, Titan... (no "Dread Cruiser"; Battleship is smaller than Dreadnought) | Strings `TAHULL00-13`, Data `TechTables.txt` |
| 7 | Overdrive cost bands | 6 bands, 1:1 to 6:1 | 8 bands ("1to1" ... "8to1"); base cost multiplier doubles per band (1, 2, 4 ... 128); 4 achievements flatten the curve | Data `DEATables.txt` `OverDriveProd`/`OverDriveRsch` |
| 8 | Wormholes | Any distance in a single turn | Travel time is distance × 0.2 (lanes are ×1, off-lane ×7), so long wormholes may take more than one turn | Data `StarLane.txt` `WarpSpeedMultipliers` |
| 9 | Interest | Timed games earn interest on surplus and pay it on debt; untimed games have no interest | No interest on savings at all (Readme). Debt still pays interest. The new-game screen says untimed games have "fixed interest rates", not none | Readme, Strings `NGTEXT26`, Data `InterestRateAdjust.txt` |
| 10 | Sole Superpower victory | A checkbox you choose | Always on; you cannot turn it off | Readme |
| 11 | Ground formation sizes | Division 2-4, Corps 5-15, Army 16-40 grunts | Target strength depends on quality: Division 2-4, Corps 10-20, Army 19-32 | Data `GCArmySize.txt` (the in-game encyclopedia still prints the manual's numbers) |
| 12 | Spy training | Queue up to 4 spies | Readme: one at a time. Data: `MaxSpiesPerBurner` = 4. Both hold: 4 wait in line, one trains at a time | Readme, Data `SpyBuilding.txt` |

## 1. Game setup

| Rule | Manual | Game | Status |
|---|---|---|---|
| Playable races | 16 stock races in 8 species | 16 races in `racemodifiers.txt` (Human, Evon, Psilon, Meklar, Cynoid, Sakkra, Raas, Grendarl, Trilarian, Nommo, Imsaeis, Eoladi, Silicoid, Klackon, Tachidi, Ithkul) plus 11 non-playable "magnate" species | Agrees; magnates are game only |
| Custom race | Spend pick points; may not start below 0 | Data `RacePickPoints`, `RacePicks` tables; string "You must have at least 0 Pick Points remaining" | Agrees |
| AI opponents | 1 to 15 | Strings contain both "You can have 1-16 players" and "0-16 players". The running game's spin box goes from 1 to 16, 8 by default (`docs/parity/observed-original.md`) | Differs: 1 to 16 |
| Turn timer | 1 to 20 minutes, or unlimited | The running game: 1 to 20 minutes, 10 by default with "Unlimited" ticked | Agrees |
| Space combat timer | Per-combat time limit or unlimited; timeout is a draw | Pref keys `MaxTimeAllowedForSpaceCombatInSeconds`, `MaxTimeAllowedForTheCombatSchedulerInSeconds`; the lobby's setting is in minutes (5 by default) or none, and a battle no one plays gets half of it, at least two minutes (`combat-and-columns.md`, pass 90) | Agrees |
| Combats per turn | Optional cap per player; extras auto-resolved | Pref key `MaxCombatsPlayerCanParticipateIn`, option "Unlimited Combats" | Agrees |
| Random events | Rare / Normal / Frequent | Data `RandomEvents.txt` `TurnsPerEventPerEmpire`: Frequent 20, Normal 10, Rare 6 | Differs in spirit: the numbers rise with frequency, so the column name is likely wrong (it acts like events per N turns). Needs a test |
| Specials | Fewer / Average / More | Same three | Agrees |
| Victory conditions | Senate, Sole Survivor, Antaran X's (all five) | Same three; Sole Superpower always on (Readme). Strings also contain an unused "Produce the heir to the Orion throne" | Differs (see table above) |
| Auto-run | Not in manual | "Auto-run to turn" option (v1.2) | Game only |
| Unused options | — | Strings for "Orion Sector Age" (Young/Middle/Old), "Starting Civilization Level" (Pre-Warp/Warp/Post-Warp) exist but are not on the screen | Game only, cut features |

## 2. Galaxy

| Rule | Manual | Game | Status |
|---|---|---|---|
| Galaxy presets | 7 presets: 150, 200, 250 (arms) and 50, 100, 175, 250 (clusters) | Same star counts, but preset B is 2 arms not 3 | Differs (name) |
| Arm/bulge split | — | Arm galaxies place ~45% of stars on arms, ~25% in the bulge, rest random | Game only |
| Star lanes | Short/Long × Few/Many/Lots | Max lanes per star 3 (Few) or 5 (Many/Lots); max length 40/60/120; lane chance 150 on a d200 minus 40 (Few) or 20 (Many) per existing lane; Lots looks at 7 nearest stars instead of 5 | Differs |
| Off-lane travel | Ctrl-click for direct travel (Readme) | Off-lane travel time ×7 vs lane | Game only |
| Lane upgrades | Lanes can be improved by tech | Levels -4 to +4; travel cost 175 down to 40 per level (100 at level 0) | Agrees; numbers game only |
| Planets per star | Up to 8 planets, each up to 5 moons; average 4 planets, 2 moons | Generated from `MOO3_Starsheet_EXP.txt` (`NumPlanetProb`, `MoonSlots`) | Agrees in principle; averages not checked |
| Planet size | 1 to 12 regions; Earth ≈ 6, Jupiter 12 | `PopCapSize` rows 1-12 | Agrees |
| Orion Guardians | — | Up to five per galaxy, guarding ruined homeworlds (Readme) | Game only |

## 3. Planets and habitability

| Rule | Manual | Game | Status |
|---|---|---|---|
| Rings | Red 1/2, Yellow 1/2, Green 1/2, Sweet Spot, Paradise | Same 8 rings | Agrees |
| Max population by ring | Yellow 40-50%, Green 70-85%, Paradise 120% | Paradise 1.2, Sweet 1.0, G1 0.85, G2 0.7, Y1 0.55, Y2 0.4, R1 0.25, R2 0.1 (`PopCapRing`) | Mostly agrees; Yellow 1 is 55%, not 50% |
| Red planets | Biodomes only | Red still has 25%/10% max pop | Agrees (manual gives no number) |
| Building maintenance | +100% on Red, +50% on Yellow | Not found in data | Manual only |
| Gravity | 5 levels; 100% at ideal, -25% or -50% off ideal | `GravityEffects` gives distance 0/1/2 between preferred and actual; `GravityPenalties` 1.0 / 0.75 / 0.5 | Agrees |
| Mineral richness | 6 levels; Rich ≈2×, Very Rich ≈3×, Ultra ≈4× Average | `MineEfficiency` 1, 2, 3, 5, 8, 12 (Average is called "Abundant") → Rich 1.67×, Very Rich 2.67×, Ultra 4× | Roughly agrees |
| Fertility | Lush (best) to Toxic | 9 levels, efficiency 0, 0, 0.5, 1, 2, 3, 5, 8, 12 | Game only (numbers) |
| Terrain | Plains farm, Mountains mine | `MineralTerrainMod` -1/0/+1 (Plain/Broken/Mountain) for every species; `FertilityTerrainMod` +1/0/-1, reversed for Geodic, zero for Cybernetik | Agrees. Readme says Silicoids mine best on Plains and terrain has no effect on Cybernetiks: the data reverses only Silicoid *farming*, and only Cybernetik *farming* ignores terrain |
| Moons | Add mining/farming/pop bonuses | Not in tables | Manual only |
| Terraforming | Achievements set max rings and cost; maintenance keeps it | `TerraformCost`: cost multiplier 1.8 → 1.2 and first-ring cost 200 → 60 over 0-8 achievements; maintenance 5% of terraform cost | Agrees; numbers game only |

## 4. Population

| Rule | Manual | Game | Status |
|---|---|---|---|
| New colony | Starts with 1 pop point | Readme: Yellow pod gives 1/2, Red gives 1/4. `MilitaryAI.txt` `StartingPopulation` (AI planning table) says colony ship 1.1 (Green+), 0.8 (Y1), 0.65 (Y2), 0.5 (R1), 0.35 (R2) | Differs; the real per-pod value is in code. Needs a test |
| Outposts | 0.1 pop (p. 46) and 0.25 pop (p. 108); manual contradicts itself | The landing (`0x6ad690`) settles the outpost's region with `MilitaryAI.txt` `StartingPopulation[climate class][OutpostShip]`, whatever the pod count; the table is not the AI's alone (`ships-and-task-forces.md`, "Landing") | Game wins (settled from the code, 2026-12-17) |
| Colony vs outpost | — | Below 1.0 pop a planet is an outpost; name shown lower-case; no building until the turn after landing (Readme) | Game only |
| Food | 1 food per pop; below 100% slower growth; 50% no growth; below 50% deaths | Starvation unrest 5 per pop unfed (`unrest.txt`); growth tables in `Population.txt`/`habitability.txt` | Agrees in principle; thresholds not in data |
| Growth rate | — | Max growth 1.0% to 5.0% by fertility (`MaxGrowthRate`) | Game only |
| Overcrowding unrest | Yellow at 75%, red at 90% of max pop | `PopMisc` `PopDensity` 0.75, 0.9 | Agrees |
| Migration | Unhappy pop leaves; Set Migration attracts | Full push/pull scoring in `Population.txt` (e.g. Green +25, Red -20, -5 per jump, will never move into unrest) | Game only (detail) |

## 5. Economy

| Rule | Manual | Game | Status |
|---|---|---|---|
| DEAs per region | 2 DEAs + 1 spaceport | Readme same | Agrees |
| Staffing | Bioharvest/Military/Recreation moderate, Mining/Research/Spaceport low, Industry/Government high | Pop per DEA 0.67, 0.33, 1, 0.33, 1, 0.67, 0.67, 0.33; spaceport needs 2 pop in the region | Agrees |
| Understaffing | — | All DEAs scale down by the shortfall (Readme) | Game only |
| Industry funnel | First N PP at 1 AU per PP where N = Industry, cost rises at each further multiple of 50 | Overdrive tables (see #7 above); each band is as wide as the planet's industry | Differs |
| Factories eat resources | Minerals per 10 Industry fall with achievements | `FactoryConversionRate`: minerals 4 → 1, food 3.2 → 1 over six levels | Agrees |
| Spaceport trade | Commuter, system, interstellar; up to 4 jumps late game | `PortDistanceDiminish` covers 1-4 jumps, falloff depends on port level 1-12 | Agrees |
| Maintenance | Not given | Buildings 5% of PP cost per turn; FLUs, spies, leaders 5%; ships 0.5% active, 0.1% reserve; armies 0.8%/0.4%, divisions 0.3%, corps 0.2% (`UnitValues.txt`) | Game only. Note the readme lists Divisions 0.3% and Corps 0.2%, but a Corps is bigger than a Division; data agrees with the readme, so keep it |
| Scrapping | Quick money | 50% scrap value for buildings and ships | Game only (number) |
| Military-political policy | Peace & Prosperity 10%, Peace Through Strength 20%, Limited 30%, Total 50%, Holy 67% of revenue | `EconUnrest` `MilSpendingCap` 10/20/30/50/67 | Agrees. Game only: spending floors 0/0/15/25/33% with unrest if under, and unrest if over the cap |
| Tax | Each species/gov tolerates a level | `GovtTaxPercents` by government (total 30-40%, empire share 26-40%) and `UnrestTaxAdjustment` | Agrees; numbers game only |
| Empire grants | Go where needed | 10 lowest-univalue requesting planets get them; 5% lost in transfer (`MoneyTransferInefficiency`) | Game only (detail) |
| Planet gift to empire | — | Planets can give cash above 10× income to the empire (v1.2) | Game only |
| Pollution | Funded from the slider | The planet pays to clean up on its own, and building costs more once it absorbs no more; what it cannot pay for cuts its areas' output by 1/250 for each unit a region has (pass 173). Also 20 pollution levels, efficiency down to 0.05; Saurian and "tolerant" thresholds (`PollutionMess`) | Game only (numbers) |
| Piracy | — | 1 per inhabited region; -1 per hull size of combat ships in system; shields -1/10 of strength (Readme) | Game only. The code agrees and adds one for each missile, direct fire and fighter base and the system ships' hull sizes; 3 unrest a point from turn 2 ([`government-unrest-research.md`](../reverse-engineering/government-unrest-research.md), Piracy). Ported (7.4) |
| Tribute | — | Valued at 1% of payer GDP, paid 1/18 per turn; surrender 3-8% or 1-3.5% of income (Readme) | Game only, numbers in code |

## 6. Research

| Rule | Manual | Game | Status |
|---|---|---|---|
| Schools | 6: Economics, Energy, Biology, Mathematics, Physical, Social | Same 6 plus a hidden "Antaran" field for the X's (`TechFields`) | Agrees |
| Cost curve | — | Field cost = multiplier × exponent^level; exponent 1.318-1.375 by school; Antaran ×1000 | Game only |
| Speed | — | v1.2.5 slowed tech by about 33% | Game only |
| Overruns | Can raise cost or time; spies and Oppressometer raise them | `Research.txt` overrun tables, funding levels (¼, ½, ¾, full, crash), risk levels | Agrees; numbers game only |
| RP cost | 1 AU per RP while green, then 2, 3... | Same overdrive tables as industry (`OverDriveRsch`) | Differs (see #7) |
| Not every tech every game | Stated | Tech tree is randomised per game in code | Manual only |

## 7. Government, unrest, labour

| Rule | Manual | Game | Status |
|---|---|---|---|
| Government types | 10 types, not all at start | 10 named types plus a "Unique" column in `GovernModifiers.txt`; grouped into Absolutist, Representative, Collectivist series (Readme) | Agrees; "Unique" is game only |
| Changing government | Causes unrest | Same series: unrest +10, +8, +6, +4, +2 over 5 turns; different series: +30, +25, +20, +15, +8 (`GovChange`) | Agrees; numbers game only |
| Oppressometer | Higher = fewer spies, more unrest, more overruns | Readme: range 1-10, chance of HFOG rise = setting %. Data gives a preferred value 2-8 per government and species; unrest is now from distance to that preference | Agrees; the 1-10 range is Readme only |
| Heavy Foot of Government | Shown on Empire screen | Grows past 16 people to a planet, faster past 4 planets (`HFOGDivisors`), v1.2 rewrite | Game only |
| Unrest levels | Happy / high unrest / revolt | Content, Unrest 1-3, Revolt, Subjugated; DEA efficiency 1, 0.75, 0.5, 0.25, 0, 0 | Agrees; detail game only |
| Government DEAs | Reduce unrest, ground combat ends when last one falls | Unrest reduction per government type (`Governmod`) | Agrees |
| Forced labour | Harsher = more output, shorter life, unrest | `ForcedLabor.txt` | Agrees; numbers game only |
| Development plans | Primary / secondary / tertiary emphasis; 5 custom classifications | `DevelopmentPlans.txt` | Agrees |

## 8. Personnel

| Rule | Manual | Game | Status |
|---|---|---|---|
| Leaders | Max 4; can cost up to 10% of tax revenue | Hard limit of 4 enforced since v1.2; `UnitValues` has a 5% rate for leaders, but nothing found charges it | Limit agrees; no cost found |
| Spy types | 6 mission circles | 8 in UI data (adds Administrative, Intelligence); costs only exist for the 6 | Differs; treat as 6 |
| Spy stats | Cloak, Dagger, Luck, Loyalty | Same (`Sp*` modifiers); base loyalty 95 | Agrees |
| Spy training queue | Up to 4 | See #12 above | Conflict |
| Counter-spies | — | Unassigned spies defend at home (Readme) | Game only |

## 9. Diplomacy and the Orion Senate

| Rule | Manual | Game | Status |
|---|---|---|---|
| Relation levels | 17 levels, Feuding to Solidarity | Same 17 (`BaseRelations.txt` `RelationBar`, -200 to +182, mostly in steps of 24) | Agrees |
| Relation states | No Contact, Enforced Peace, Treatied, No War No Peace, At War | Same in `MilitaryAI.txt` | Agrees |
| Rules of engagement | Quiet Front, Defensive Front, Total War | Defaults: treatied → 0, no war/enforced peace → 1, at war → 2 | Agrees |
| Trade agreements | Cost money at first, pay off later; size-based | Start at -0.1, grow toward a size-based cap; improving needs +25% (Readme) | Agrees |
| Senate bills | Membership, commendation, condemnation, sanctions, embargo, expulsion, war, cease... | 13 proposal types and 25 laws in `OrionSenate.txt` | Agrees; law list is game only |
| Bill process | Propose, next turn second, vote yes/no/abstain | Strings match | Agrees |
| Presidency vote | Majority; New Orions have more votes | New Orions 100 + 25 per star + 10 per planet + 3 per pop; others 5 per planet + 1 per pop (`VoteParams`) | Agrees; formula game only |

## 10. Ships and shipyards

| Rule | Manual | Game | Status |
|---|---|---|---|
| Hull classes | 14 ships, 14 orbitals | 14 hulls (`Hull00`-`Hull13`), capacity 50 → 4,615, cost 50 → 11,122 | Differs in names (see #6); orbital names not checked |
| Shipyard buildings | 10 buildings, +1 hull each, max 14, each costlier | Same 10 (`Hull_Bld+=1`), cost 150 → 650 | Agrees |
| Starship / system ship / orbital | Starships have jump drives; system ships can't leave; orbitals are fixed | Same | Agrees |
| System ships retreat | — | Never retreat (Readme) | Game only |
| Default sub-light speed | 500 | Not in data | Manual only |
| Weapons | Beam, Particle, Mass Driver, Fusion; missiles; fighters | `WeaponsTable.txt`, `MissileInfo.txt`, `fighterweapons.txt` | Agrees; numbers game only |
| Planet destroyer | Stellar Converter | Needs a Very Heavy mount or bigger (Readme) | Game only |

## 11. Task forces

See #1 and #2. Also:

| Rule | Manual | Game | Status |
|---|---|---|---|
| Ring rules | Pickets: recon only. Escorts: LR/SR attack, point defence. Core: LR/SR attack, point defence, mission ships | `MissionShipRules` Core/Escort/Picket flags match | Agrees |
| Mission ship lists | Per manual | Data adds Planet Destroyer to Long Range (v1.2.5) | Mostly agrees |
| Disbanded ships | Offline "a few turns" in reserve | Not in data | Manual only |

## 12. Space combat

| Rule | Manual | Game | Status |
|---|---|---|---|
| Real time, 2 sides, 10 task forces per side | Stated | The same, in code | Agrees |
| Draw blocks colonising next turn | Stated | Landing waits while ships of a non-ally are at the star | Game differs in how |
| Outposts | — | Cannot be attacked in space combat; need a colony (Readme) | Game only |
| Ganging up | — | As the Readme says, in code: a ship two or more enemies are after hits 0.7 times as often, one nobody is after has its fall-off ends doubled (`combat-and-columns.md`, "Ganging up and suppression"). `SpaceCombat.txt`'s suppression modifiers (0 / 0.05 / 0.3 / 1.0 by engagement, scaled by crew quality) are never read | Readme agrees; the sheet is data only |
| Shields | Absorb part of each hit | Recharge time, 40% re-enable threshold, 1/3 of excess damage hits the generator | Game only |
| Bombardment | 4 × 25% or all at once | The same, in code | Agrees. Multiplayer bombardment control was removed in v1.2.5 |

## 13. Ground combat

| Rule | Manual | Game | Status |
|---|---|---|---|
| Formation sizes | See #11 | `GCArmySize` by quality | Differs |
| Formation mix | ≤1/3 off-type units; ≥50% cadre at the stated quality | The same, in code, with a limit on support units | Agrees |
| Unit types | Infantry, Marine, Mobile, Armored, Battleoid | Same plus Militia, PsyOps, Commandos, Hackers, Command Center, Magazine (`GroundCombat.txt`) | Game only extras |
| Battle plans | 22 named plans | 23 attacker and 23 defender codes; matrix gives attacker effectiveness %, defender gets 200 − that (`BattlePlan.txt`). Defenders have "Fortify" instead of Vertical Envelopment; plans unlock by leader level 0-9 (`Restrictions.txt`) | Game only (detail) |
| Capture | Win when last Government DEA falls | Also a chance to steal a random tech (v1.2) | Agrees; tech theft game only |
| Militia | — | Raised from population by settled regions and size (Readme) | Game only |

## 14. Victory and endgame

| Rule | Manual | Game | Status |
|---|---|---|---|
| Antaran X's | 5 needed | "Discover All Five X's" | Agrees |
| Expeditions | Small/large task forces sent off-map | Lottery each turn: destination, archaeology and inbound phases (`Antaran.txt`) | Game only |
| PowerGraph | Weighted population, research, wealth (treasury /100), military | Race pop ×4, species ×2, other ×1; treasury /100; military unit weights (`PowerGraph.txt`) | Agrees |

## 15. AI and difficulty

| Rule | Manual | Game | Status |
|---|---|---|---|
| Difficulty | AI aggression only | Impossible exists. Medium/Hard/Impossible give flat economy bonuses (e.g. Hard: +10% growth, +8 manufacturing, +6 research, -10 unrest, +1 spy skills); presumed to apply to AI empires | Differs |
| AI targets humans | — | v1.2: more likely to attack humans on Hard/Impossible; v1.2.5: AI spies treat humans and AI alike | Game only |

## 16. Multiplayer (hard requirement for the rewrite)

The manual's multiplayer chapter is short. What the game shows:

| Rule | Manual | Game | Status |
|---|---|---|---|
| Connections | LAN broadcast, direct IP, GameSpy | Same; GameSpy uses `master.gamespy.com`, host port 25711. GameSpy closed in 2014, so internet lobby is dead | Agrees |
| Resume | All players can resume a saved MP game | Host copies the save to clients ("Copy Save Game"); v1.2 fixed player-to-empire assignment | Agrees |
| Host loss | — | Host must be a player; if the host empire is eliminated the game stops and another player must host and resume (Readme) | Game only. **The rewrite should not end the session when the host loses** |
| Disconnect | — | "has disconnected. Empire is reverting to AI control." | Game only |
| Turn flow | Everyone ends turn, then processing | Wait screens in order: Choosing Empires, Receiving Command Keys, Empire Turn Commands, Space Combat, Space Bombardment, Ground Combat, Aging Galaxy | Game only. Gives the phase order for our turn pipeline |
| Sync model | — | Exe has encrypted per-player command buffers, a data-directory checksum and a version-mismatch check; RNG class `tWHRandomNumberGenerator` with three seeds (`startingSeedX/Y/Z`), i.e. Wichmann-Hill | Game only. Confirms the original used lockstep over commands. Our `GameRng` (SplitMix64) is fine; we do not need to match Wichmann-Hill unless we want to replay original saves |
| Combat in MP | Up to N combats per player; others auto-resolved | Same; v1.2.5 fixed a client hang watching the last combat and removed bombardment control after ceding combat | Agrees |
| Chat | Global chat | v1.2 adds allies / enemies / one empire targets | Game only |
| Timed turns | Turn timer with interest/debt pressure | Interest on surplus removed; debt interest by time segment (`InterestRateAdjust.txt`, 10 segments, -3 to +3) | Differs |
| Known MP sync bug | — | New Orion "Great White Smackdowns" caused desync; fixed in v1.2 | Game only. Shows any code path that runs only on one machine breaks lockstep |

## Data quirks found in the shipped tables

These are inconsistencies in the original data that the rewrite has to make a
choice about. Decide once and record it in code.

1. `BattlePlan.txt`: the `D_MAS` row has 24 values for 23 columns, so every
   value after the first few may be shifted by one. Check how the exe reads
   it before trusting that row.
2. `bonustables.txt`: in `MiscParams`, the defender rows' string tags are
   shifted by one (`D_PA` carries `GCMND_VE`, `D_SW` carries `GCMND_PA` ...).
   The numbers likely belong to the row name, not the tag.
3. `racemodifiers.txt`: the Human row has no food/environment/tech columns,
   unlike every other race.
4. `RandomEvents.txt`: `TurnsPerEventPerEmpire` rises with frequency
   (Rare 6, Frequent 20); the name or the values are backwards.
5. Readme race presets don't match data for some races: Klackon growth
   readme +30% vs data ×1.15; Silicoid readme -25% vs data ×0.85; Grendarl
   readme +15% vs data ×1.25. Data wins.
6. Several unused or obsolete tables are still shipped (`DevelopmentPlans`
   says one table "is no longer in use").
7. `unrest.txt` and the exe disagree in three places (found in Ghidra pass 7,
   [`government-unrest-research.md`](../reverse-engineering/government-unrest-research.md)):
   military *under*-spending reuses `UnrestPerExcess` and so lowers unrest
   instead of using `UnrestPerDeficit`; the `Societal Corruption` row is
   zeroed in code; the `TechAdvance` row ("formula in code") has no handler.
   Decided by cthis (2026-12-22), replacing the earlier proposal: the port keeps
   the original (none of the three applies, as nothing calls the spending kinds);
   plan row 10.4 ("1.3 plans") later adds military spending unrest as the sheet
   intends (`UnrestPerDeficit` under the floor) and tech advance unrest as a small
   portion of it. Societal Corruption stays off.

## Once not confirmed, now answered

These could not be settled from the manual, the readme or the data. The
original's code answers them (pass 190, unless another is named). None was
tested in the running game except the first.

| Question | Answer |
|---|---|
| AI opponent range, turn timer range | 1 to 16 computer players, 1 to 20 minutes, seen in the running game ([`observed-original.md`](../parity/observed-original.md)) |
| Starting population of colony and outpost pods | `StartingPopulation` in `MilitaryAI.txt`, by the race's climate class for the planet. A colony ship lands it once for each pod, an outpost ship once whatever its pods ([`ships-and-task-forces.md`](../reverse-engineering/ships-and-task-forces.md)) |
| Industry funnel band width | The planet's industry. Each of the eight price tiers sells that many points, and the last sells all that is still needed ([`economy-turn.md`](../reverse-engineering/economy-turn.md), "Money for the build queues"). The manual's steps of 50 are not there |
| Building maintenance surcharge on Yellow and Red planets | None. Upkeep is cost times rate, times the Heavy Foot of Government and the `mMaintAU` modifiers; the climate is not read (same file, "Planet upkeep") |
| Moon bonuses | Moons add to the population limit, and can raise a planet's mining and farming ([`population.md`](../reverse-engineering/population.md); `economy-turn.md`, "Moons") |
| 10 task forces and two sides in a space battle | Both true. System ships count as one of the 10, and at most 18 of them fight. Allies join a side ([`combat-and-columns.md`](../reverse-engineering/combat-and-columns.md), "Finding battles") |
| A draw blocks colonisation next turn | Not a rule of its own. A landing waits while ships of an empire other than an ally are at the star, so it waits after a draw that leaves them there |
| Bombardment in 25% steps | True: level 1 to 4, each a quarter of the strength ([`ground-combat.md`](../reverse-engineering/ground-combat.md), "Ordering a bombardment") |
| Ground formation mix | True, checked by `0x5911b0` when a person builds one. With `n` the size from `GCArmySize`: at least half of `n`, rounded up, at the stated quality or better; at most `n` combat units; at most a third of `n` combat units of another type; and at most 1, 4 or 9 support units for a division, corps or army. The quality check counts units of any type (original bug 69). Ported in pass 196 |
| Spy queue, 1 or 4 | Both. The line holds `MaxSpiesPerBurner` (4) plus the `SpyTotal` modifiers, and only the first in line trains ([`spies.md`](../reverse-engineering/spies.md), "The budget and recruiting") |
| Default sub-light speed 500 | Not found. The original's own designs take the engine's top speed times the mission's `Speed` share; in the designer a person types the speed |
| Leaders cost "up to 10%" | Nothing was found that charges for leaders. `CostandValue` has a `Leaders` row (0.05), but no code that asks for a rate from that table asks for it |
| "Fixed interest rates" in untimed games | Debt costs a fixed 8% a turn, and savings earn nothing (pass 103, `economy-turn.md`, "Debt interest") |
| Whether difficulty bonuses apply only to AI empires | Yes: `DifficultyModifiers` are added only for computer players, and not for a person's empire under auto-run ([`government-unrest-research.md`](../reverse-engineering/government-unrest-research.md)) |

## What this means for the rewrite

* Load rules from the player's own `Spreadsheets.mob` at runtime (it's a
  ZIP of text tables), not from hard-coded manual values. That also keeps
  original data out of this repository.
* Use the game's task force sizes and mission minimums, the 8 overdrive bands,
  the 7 galaxy presets and 7 lane presets, and four difficulty levels.
* Keep the original turn phase order from the multiplayer wait screens.
* Fix the original's host-loss rule: losing as host must not end the game for
  everyone.
