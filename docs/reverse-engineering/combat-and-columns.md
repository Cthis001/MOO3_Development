# Combat damage and spreadsheet usage (Ghidra passes 4 and 5)

Notes from the fourth and fifth passes over `moo3.exe`. They are written from
reading the decompiler output. No decompiled code is copied here. Addresses
are virtual addresses in the GOG `moo3.exe` (image base `0x400000`).

## TL;DR

- **The simulation uses fixed-point numbers, not floats.** Almost every game
  quantity is a signed 64-bit integer with 16 fractional bits (value =
  raw / 65536). A family of small helpers at `0x6f3af0`-`0x6f4990` does the
  arithmetic. The Rust rewrite can copy this choice: it makes turns
  deterministic across machines, which lockstep multiplayer needs.
- **Ship damage runs through the components in order: shields, then armor,
  then hull.** Each component class (`tSC_Shields`, `tSC_Armor`, `tSC_Hull`,
  `tSC_Weapon`, `tSC_MissileRack`, `tSC_FighterBay`) has the same 7-slot
  vtable, and slot 5 is the "take this hit" handler.
- **Armor blocks by chance, scaled by how intact it is.** The armor handler
  rolls 0-999 against (armor left / armor max) x 1000 x a factor from the hit.
- **The game names 545 spreadsheet tables and columns as strings in code,
  and 148 more as 8-character tags.** The full table is below. Some sheets are
  never named, which marks them as text or UI data, or as read by position.

## Fixed-point numbers

| Helper | What it does |
|---|---|
| `0x6f3af0` | Set to zero |
| `0x6f44b0`, `0x6f4490`, `0x6f4960` | Make from an integer (shift left 16) |
| `0x6f3b30` | Convert to integer, truncating (64-bit divide by 65536) |
| `0x6f41e0` | Copy |
| `0x6f43d0`, `0x6f43f0` | Add, subtract (with carry across the two halves) |
| `0x6f4410` | Multiply two fixed values: 64-bit product, then divide by 65536 |
| `0x6f4310` | Divide two fixed values: shift the dividend left 16, then divide |
| `0x6f4900`, `0x6f4930` | Multiply, divide by a plain integer |
| `0x6f4110`, `0x6f4130` | Greater than, less than (another fixed value) |
| `0x6f44d0`, `0x6f4560` | Greater than, less or equal (a plain integer) |
| `0x7bd320` | Compiler runtime: signed 64-bit divide |

Division truncates toward zero, as C does. The rewrite should match that, or
results drift from the original over many turns. Rust's `i64` division also
truncates toward zero, so a thin `Fixed(i64)` newtype with the same rules is
enough. A product is the two raw values multiplied, then divided by 65536
with the same divide (`0x6f42a0`), so it truncates toward zero too; the
port rounded negative products down until pass 176.

## Ship component damage

Every ship component object has a small "state" byte at `+4`, and a hit
object is passed in. The hit carries the incoming damage at `+0x68` (fixed),
a time stamp at `+0x84`, more factors at `+0x70` and `+0x78`, a "destroyed"
byte at `+0x80`, and a bit field of results at `+0x88`. Slot 5 handlers only
act when the hit's state is 2 (taking damage); other states are setup and
bookkeeping.

**Shields** (`tSC_Shields` slot 5 → `0x53f3c3`):

1. Regenerate first: shield strength grows by a rate times the time since
   the last hit, divided by 100, capped at the maximum. The handler keeps the
   last time stamp on the shield.
2. If any shield is left, the damage is reduced using a shield factor and the
   hit's `+0x70` value. Either the shield soaks all of it (the rest of the
   damage becomes zero) or the shield is used up and the rest passes on.
3. Result bit `2` ("shield hit") is set.

**Armor** (`tSC_Armor` slot 5 → `0x53f554`):

1. Skip if the armor or its maximum is zero, or the ship is already destroyed.
2. Chance = armor left / armor max x 1000 x the hit's `+0x78` factor. Roll
   with the game RNG's range function (`0x6f67b0(0, 1000)`).
3. If the roll is under the chance, the armor takes the hit: either it soaks
   all the damage or it is worn through and the rest passes on. Result bit
   `4` is set.

**Hull** (`tSC_Hull` slot 5 → `0x53f6e0`, a switch on the state byte):

- In state 2, the hit's remaining damage is subtracted from the hull. If
  damage is still left and the hull is at or below zero, the ship is marked
  destroyed (`+0x80 = 1`) and result bits `0x18` are set. Otherwise bit `8`.
- States 4, 5 and 6 copy or reset hull values (repairs and resets between
  combat rounds, by the look of the fields touched).

So the order is shields, then a chance-based armor save, then hull, with
regeneration of shields done lazily from time stamps rather than once per
round. The `tQuery_*` classes (`tQuery_FireWeapons`, `tQuery_EstimatedDamage`,
`tQuery_RangeModifiers`, and others) are the questions combat code asks of
ships and components. Their slot 0 functions are only destructors; the work
is in their later slots and in the coordinator class `tSCD_CoordinateCombat`.

### Weapon stats read from the sheets

One loader function (`0x5a73c0`) switches on the weapon column tags. It
covers the same 12 columns in `WeaponsTable`, `MissileInfo` and
`fighterweapons`: `FireDlay`, `NearDamg`, `FarDamag`, `DmgDisSt`, `DmgDisEn`,
`DmgDelta`, `MaxAccry`, `AccDisSt`, `AccDisEn`, `SystCost`, `UniSpace` and
`ArmrPier`. Damage and accuracy each have a near value, a far value, and a
start and end distance for the fall-off between them. Armor piercing is a
separate stat.

The same tags are also rows in `Modifiers/Modifier Scale`, and the
`t*Modification` classes (`tShipWeaponModification`,
`tMissileWarheadModification`, `tFighterWeaponModification`) read them. So
weapon mods change the base stats through the modifier table, not through
code paths of their own.

## Which code reads which spreadsheet

Two scans, both against `Spreadsheets.mob` from the install:

1. `colstrings.py` joins every sheet, table and column name with the strings
   each function refers to (from `functions.tsv`). 545 names match.
2. `tagscan.py` finds 8-character tags the code builds from two 32-bit
   immediates (for example `"NearDamg"`), and joins them with the sheets'
   row and column names. 148 match.

Most sheets have one loader function that names all of its tables. The
biggest are `0x58fbd0` (ground combat and its bonus tables, 47 names),
`0x5bf110` (diplomacy: `BaseRelations`, `ForeignRelations`, 37), `0x667f90`
(`DEATables`, the planet economy, 28), `0x5c52a0` (`OrionSenate`, 21) and
`0x557d60` (`Research` and `GovernModifiers`, 20).

"Never named in code" does not mean unused. `SpaceCombat`, though, is never
read: see "Ganging up and suppression". (`tGameStateSpaceCombat` loads the
`SpaceCombat.dat` screen layout through `0x743940`, not the sheet.)
Sheets such as the `Diplo*` text lists and `Effects` are text or
presentation data. `SciRep*` and `Roadblocks` are never read at all (`masters-notes.md`). `CheatCodes`, `MoleNames`, `PlanetLabels` and `StmtInput`
have no loader we can see.

The `Modifiers/Modifier Scale` rows are the most widely used names (132 of
the tags). That table works as a global list of named modifiers that code
anywhere can look up, from leader stats (`LeadAbil`, `LeadLuck`) to farming
(`BioHaEff`) to diplomacy (`CRTreaty`, `CasusBel`).

| Spreadsheet | Tables named in code | Loader function(s) | Tables never named in code |
|---|---|---|---|
| AdvanceAfterCombat | 3 of 3 | `0x58fbd0` | - |
| AIPlanet | 1 of 1 | `0x6524e0` | - |
| AITables | 1 of 1 | `0x61b7e0`, `0x61b910` | - |
| Antaran | 1 of 1 | `0x464530`, `0x6ba4c0` | - |
| BaseRelations | 9 of 9 | `0x5bf110` | - |
| BattlePlan | 1 of 1 | `0x58fbd0` | - |
| bonustables | 4 of 4 | `0x58fbd0` | - |
| CheatCodes | 0 of 1 | - | Cheats |
| CollateralDamage | 0 of 4 | - | MilitaryCollateralDamageTargets, EconomicCollateralDamageTargets, CivilianCollateralDamageTargets, EnvironmentalCollateralDamageTargets |
| DEATables | 27 of 28 | `0x667f90` | GovDraftPool |
| DevelopmentPlans | 0 of 3 | `0x6707d0` | DevelopmentPlans, PlanGravities, EmphasisLevel |
| Diplo | 1 of 1 | `0x5cb1e0`, `0x5ccfb0` | - |
| DiploExcuses | 0 of 12 | `0x5cb1e0` | SimpleExcuseAttaboy, SimpleExcuseThreat, SimpleExcuseBigstick, SimpleExcuseDow, CausalExcuseAttaboy, CausalExcuseThreat, CausalExcuseBigstick, CausalExcuseDow ...(+4) |
| DiploFormatLists | 0 of 4 | `0x5cb1e0` | Proposal Formats, Declaration Formats, Reply Formats, Speech Formats |
| DiploLeadIns | 0 of 1 | - | LeadIns |
| DiploOffers | 0 of 1 | `0x5cb1e0` | OfferPhrases |
| DiploPEmphasisLists | 0 of 56 | `0x5cb1e0` | ProposalActionBeg, ProposalActionPlead, ProposalActionReason, ProposalActionState, ProposalActionArgue, ProposalActionDeclare, ProposalActionDemand, ProposalGerundBeg ...(+48) |
| DiploREmphasisLists | 0 of 77 | `0x5cb1e0` | ReplyActionHumble, ReplyActionAppreciative, ReplyActionPolite, ReplyActionFormal, ReplyActionCool, ReplyActionCold, ReplyActionInsulting, ReplyGerundHumble ...(+69) |
| DiploSpeeches | 0 of 1 | `0x5cb1e0` | Speeches |
| DiploTables | 0 of 12 | `0x5cb1e0` | Loaded Words, Leader Personality / Quirk / Goal, Species Values, Religions, OfferItems, Quid, ProQuo, Offering ...(+4) |
| Disinformation | 2 of 2 | `0x688d00` | - |
| Effects | 0 of 3 | - | EffectTextures, Effects, EffectSequences |
| fighterweapons | 1 of 1 | `0x4ae450`, `0x58fbd0` | - |
| ForcedLabor | 11 of 14 | `0x682ef0` | ComBotLevels, PopulationPerEmancipatedFlu, FLUOppressometerFactors |
| ForeignRelations | 12 of 12 | `0x5bf110` | - |
| GalaxyConfigurations | 2 of 2 | `0x404780`, `0x4c5230`, `0x4dbb70` | - |
| GCArmySize | 1 of 1 | `0x58fbd0` | - |
| gcRaceModifiers | 3 of 3 | `0x58fbd0` | - |
| GovernModifiers | 10 of 12 | `0x557d60`, `0x687d40` | EconSettingMods, AgentOppress |
| GroundCombat | 17 of 18 | `0x410c90`, `0x4116c0`, `0x4ae450` | Atmospheric |
| habitability | 12 of 12 | `0x6c9c00` | - |
| HomeWorldDefault | 9 of 9 | `0x410c90`, `0x4116c0` | - |
| IntelligenceParameters | 0 of 8 | - | RecruitmentActivityText, RecruitmentPrimaryMissionCircle, RecruitmentOperativeTrainingLevel, RecruitmentMissionDescriptions, DossiersStatus, DossiersPrimaryCircle, DossiersSkills, DossiersLocation |
| IntelligenceSpending | 4 of 4 | `0x688d00` | - |
| InterestRateAdjust | 1 of 1 | `0x6b3c80` | - |
| LeaderBonus | 4 of 4 | `0x691710` | - |
| LeaderPersonality | 2 of 32 | `0x690d40` | PersTypeBase, PersTypeModGov, PersTypeModSocState, PersTypeModOppressLeader, PersNatureBase, PersNatureModGov, PersNatureModSocState, PersNatureModOppressLeader ...(+22) |
| MastersNotes | 1 of 1 | `0x4d0280`, `0x4ed920` | - |
| MilitaryAI | 15 of 15 | `0x686be0` | - |
| MissileInfo | 1 of 1 | `0x4ae450` | - |
| Modifiers | 0 of 1 | - | Modifier Scale |
| MoleNames | 0 of 1 | - | MoleNames |
| MOO3_Starsheet_EXP | 19 of 28 | `0x404030`, `0x406880`, `0x4083a0` | SpectralClassFromLuminClassProbBase, SpectralSubclassProbBase, PlanetSizeProbBase, AsteroidFieldProb, PlanetDiameterRegions, MoonSizeProbBase, AsteroidSizeProbBase, AsteroidSizeProbCum ...(+1) |
| Moo3Sounds | 0 of 0 | `0x4c5230` | - |
| Music | 3 of 3 | `0x4f2120` | - |
| OrionSenate | 4 of 4 | `0x5c52a0` | - |
| PlanetImages | 1 of 1 | `0x58c890`, `0x58ccb0` | - |
| PlanetLabels | 0 of 1 | - | PlanetLabels |
| PlayerColors | 1 of 1 | `0x6b3760` | - |
| Population | 9 of 9 | `0x6b8840` | - |
| PowerGraph | 2 of 2 | `0x6b9ed0` | - |
| racemodifiers | 3 of 23 | `0x423420`, `0x423940`, `0x4bad60` | RaceBioharvesting, RaceMining, RaceManufacturing, RaceResearch, RaceTrade, RaceEnvironmental, RaceEconomics, RaceAccuracy ...(+12) |
| RadioShowTags | 8 of 8 | `0x58fbd0` | - |
| RandomEvents | 2 of 3 | `0x6ba4c0` | Misc |
| Research | 7 of 7 | `0x4e6810`, `0x557d60` | - |
| Restrictions | 1 of 1 | `0x58fbd0` | - |
| Roadblocks | 0 of 5 | - | Roadblocks, RoadblockTime, RoadblockPositiveEffects, TechMods, TechModsUsage |
| SCD_Effects | 2 of 2 | `0x537630` | - |
| SciRep Text Tags | 0 of 0 | - | - |
| SciRep | 1 of 4 | `0x5ccfb0` | SciRep Formats, TechnologyType, TechnologyMode |
| SciRepDetails | 0 of 9 | - | DetailProjectAvailable, DetailProjectComplete, DetailRoadblockDiscovered, DetailRoadblockBenefit, DetailProjectSabotaged, DetailBreakthroughOccurs, DetailProjectKnowable, DetailFieldOpened ...(+1) |
| SciRepExplains | 0 of 9 | - | ExplainProjectAvailable, ExplainProjectComplete, ExplainRoadblockDiscovered, ExplainRoadblockBenefit, ExplainProjectSabotaged, ExplainBreakthroughOccurs, ExplainProjectKnowable, ExplainFieldOpened ...(+1) |
| SciRepIntros | 0 of 9 | - | IntroProjectAvailable, IntroProjectComplete, IntroRoadblockDiscovered, IntroRoadblockBenefit, IntroProjectSabotaged, IntroBreakthroughOccurs, IntroProjectKnowable, IntroFieldOpened ...(+1) |
| shipVisualInfo | 0 of 2 | - | shipFiles, shipVisualInfo |
| Sitrep | 1 of 3 | `0x4d0280`, `0x587d50`, `0x588090` | Sitrep Formats, ReportType |
| SitrepFilters | 0 of 2 | - | SitrepUrgencyValues, SitrepCentralizationValues |
| SpaceCombat | 0 of 6 | - (never read) | Snapshots, Shields, Maneuver, Base Suppression Modifiers, Crew Quality Modifiers, Base Delays |
| Specials | 10 of 14 | `0x409400`, `0x6c7060`, `0x6c8240` | CacheTable, RefugeeTable, RuinsTable, SlaveRacesTable |
| SpyBuilding | 5 of 5 | `0x6d08a0` | - |
| SpyMissionDieMods | 5 of 6 | `0x6d0d00` | MoleMissionRollMods |
| SpyMissionDieRolls | 4 of 4 | `0x6d0d00` | - |
| SpyMissions | 2 of 3 | `0x6ced70` | SampleSpyMissionTable |
| SpyNames | 1 of 1 | `0x6d1ac0`, `0x6d1e90` | - |
| SpyScandals | 6 of 7 | `0x6d14d0` | Misc Cover Up and Scandal |
| SpySkills | 2 of 3 | `0x6d1ba0` | SpySkillAssignmentByRace |
| StarLane | 2 of 2 | `0x6dced0`, `0x6dd240` | - |
| StarNames | 1 of 1 | `0x4091f0` | - |
| StartShips | 2 of 2 | `0x6383b0`, `0x672d40` | - |
| StmtInput | 0 of 1 | - | StmtInput |
| SystemEvalModifiers | 7 of 7 | `0x404230`, `0x410c90`, `0x4116c0` | - |
| TaskForceRules | 3 of 3 | `0x5a0c80` | - |
| TechTables | 5 of 5 | `0x5553e0`, `0x555690`, `0x556160` | - |
| terrainmaps | 5 of 5 | `0x6b0d50`, `0x6b1040` | - |
| UnitValues | 1 of 2 | `0x563bc0`, `0x6b9ed0` | Draft Pool |
| unrest | 7 of 7 | `0x687550` | - |
| WeaponsTable | 1 of 1 | `0x4ae450` | - |


## Combat sheets as loaded (5.1)

`moo3_data::rules::combat` reads four sheets into `GameRules::combat`:

* `WeaponsTable` (24 ship weapons): the twelve shared stats plus shield
  penetration (`ShldPen`), type (`Beam`, `Plasma`, `Particle`, `Mass`),
  tech level, index and a size fudge factor.
* `MissileInfo` `Warheads` (10): the same stats and a size modifier. The
  other blocks in that file are designers' notes, not tables.
* `fighterweapons` `Weapons` (12): the same stats and the fighter-only
  columns (`MaxShrnk`, `MinFactr`, `MinimSiz`, `ShieldDmg`, `HullDMod`,
  `DamagCap`, `Fragilty`).
* `SpaceCombat`: snapshot length, shield recharge time, the strength at
  which a collapsed shield comes back on, the share of excess shield
  damage that hits the generator, the maneuver modifiers (rear armor
  save, masking and flanking accuracy), suppression modifiers by level
  (unengaged, lightly engaged, under fire, stunned), crew quality
  modifiers (Recruit 2.0 to Elite 0.5) and the AI's think and tracking
  delays.

Combat time is in microseconds: a snapshot is a million, one second. The
original's combat is a real-time 3-D simulation (formations, maneuvering,
missiles and fighters in flight, `tSCD_*` events). The multiplayer
design ships auto-resolve first; how closely it can follow the original
depends on decoding the round loop below.

## Weapon fire (pass 12)

**Stat indexes.** `0x5a73c0` turns a column tag into a stat index:
`FireDlay` 0, `Multfire` 1, `NearDamg` 2, `FarDamag` 3, `DmgDisSt` 4,
`DmgDisEn` 5, `DmgDelta` 6, `MaxAccry` 7, `AccDisSt` 8, `AccDisEn` 9,
`SystCost` 10, `UniSpace` 11, `ShldPen` 12, `ArmrPier` 13, anything else
15. `0x5a6f90` reads stat `i` of weapon `n` from a table of 17 fixed-point
values a weapon (indexes above 14 give zero). Its callers are the AI's
tech evaluation (`0x656620`) and the combat ship builder (`0x520260`,
`0x520e80`).

**Combat ships.** `0x520260` builds a ship's combat object from its
design: one component each for armor (`tSC_Armor`) and hull
(`tSC_Hull`), then one for each missile rack, shield generator, fighter
bay and weapon mount (`tSC_Weapon`, one per mount), numbered in order.
Ship modifiers in the design's other parts multiply the hull's
offensive and defensive targeting ranges (`OffTgtRg`, `DefTgtRg`) and
its near damage, far damage and accuracy, but a part's first modifier is
skipped ("Sensors, ECM and cloaks").

**Firing** is the weapon component's query handler (`0x53f890`), case
4. The fire-weapons query carries the distance (a value times a scale),
an accuracy modifier, near and far damage modifiers, and at `+0xa0` how many
enemies are after whoever fires ("Ganging up and suppression"):

1. The weapon's next fire time becomes now plus the fire delay times 100.
2. If that is 0, both fall-off ends are doubled. If it is 2 or
   more, accuracy is multiplied by 0.7 (a float constant).
3. Accuracy is the weapon's maximum times the modifier. The chance to
   hit is that up to the accuracy fall-off start, nothing from the end,
   and a straight line between. It is turned into thousandths,
   truncated.
4. Damage is near damage times its modifier up to the damage fall-off
   start, far damage times its modifier from the end, and a straight
   line between the plain near and far values. The modifiers do not
   apply in between, which looks like an oversight in the original; the
   port keeps it.
5. One roll from 0 to 999 per shot (`Multfire`): under the chance is a
   hit. The handler then sends the target a hit record: the damage, three
   more stats of the weapon (`DmgDelta`, `ArmrPier`, `ShldPen`), a value from
   stat 14 (`Visual`), and the hits and misses.
6. Each hit then does a whole number of damage at random (`0x470a30`): from
   the damage less `DmgDelta`, both cut to whole numbers and never below 0, up
   to the damage. A planet's beam base multiplies the delta by its own
   `DmgDelta`; missiles and fighters keep the item's (`0x520e80`). The AI's
   estimate does not know of it.

The shots and the fire delay are the design's (`+0xa8` and `+0xb0`, read by
`0x520260`), as the mount and modifications leave them, not the
`WeaponsTable` row's. At Tania a spinal mount fires every 5.5 seconds, a heavy one
every 3.0, a light one every 2.0 and point defense every 1.88, where the row says 2.5.

Case 3 is the ready-to-fire check (`0x53f8c2`): the clock has passed the next fire
time, and the weapon's accuracy fall-off end is at least the distance, cut to a whole
number. A gun out of its reach is left ready while longer ones of the same task force fire.
The port's guns did neither until network protocol 73 (`PastRules::before_reaches`). Case 5 the AI's damage estimate over a run of distances (chance
times shots over fire delay times damage, with the damage modifiers
applied at every distance), and case 7 adds the near damage to a total.

`moo3_sim::combat` ports this: `hit_chance`, `damage`, `fire`,
`next_fire` and `damage_rate`.

The distance comes from the attack's opening (`0x46f660`). It is cut to a whole number and
multiplied by the `DefTgtRg` of the very ship fired at; the accuracy and damage modifiers are always 1
("Sensors, ECM and cloaks").

## What a hit does (pass 13)

Read from the disassembly, since the decompiler loses the registers in
these jump-table cases. The hit record has the damage at `+0x68`, a
shield factor at `+0x70`, an armor factor at `+0x78`, the destroyed flag
at `+0x80`, the clock at `+0x84`, result bits at `+0x88` and what the
last component took at `+0x90`. The builder numbers the components
shield 1, armor 2, hull 3, and a hit meets them in that order.

**Shield** (`0x53f3c3`; strength, maximum, block share, recharge rate
and last hit time, from the generator's design item `+0x58`, `+0x50`,
`+0x60`):

1. Strength grows by the recharge rate times the clock since the last
   hit, divided by 100, up to the maximum.
2. If strength is above zero, the shield blocks damage times the block
   share times the hit's shield factor, or the whole hit if that is
   more. Strength drops by what it blocked and can go below zero; the
   shield is then down until it recharges. Bit 2 is set.

**Armor** (`0x53f554`; points, maximum and a threshold, from the design's
`+0x98` and `+0xa0`):

1. Nothing if the maximum or the points are zero or less, or the ship is
   already destroyed.
2. Chance = points / maximum x 1000 x the hit's armor factor, truncated;
   a roll of 0 to 999 under it blocks. Bit 4 is set.
3. A blocked hit below the threshold does nothing. One below the points
   wears them down and stops. One at or above the points wears the armor
   away, and then the original subtracts the armor, already set to
   zero, from the damage: the whole hit goes on to the hull. That looks
   like a bug; the port keeps it.

**Hull** (`0x53f6fe`, points from the design's `+0x80`): the remaining
damage comes off the hull. If any damage was left and the hull is at or
below zero, the ship is destroyed (bits `0x18`), otherwise bit 8. Damage
past zero is not counted as taken.

The hull's other cases (`0x53f799` to `0x53f83a`) copy values in and out
of query records: repairs and reports between rounds.

`moo3_sim::combat::Defenses::take` ports this.

The hit's shield and armor factors are, as far as the data shows, the
weapon's `ShldPen` and `ArmrPier`: the fire handler copies three of the
weapon component's values after the damage into the hit message, and
those two are the only per-weapon stats of that kind (a Particle Beam's
`ShldPen` of 0.1 makes shields block a tenth as much of it). Which
component offset holds which has not been traced through the builder,
so this is an inference. `Weapon::from_design` builds a combat weapon
from a design and `Weapon::hit` makes the hit.

## A ship's defenses from its design (pass 15)

The combat ship builder (`0x520260`) makes the armor (component 2) from
the design's cached totals at `+0x98` (points and maximum) and `+0xa0`
(threshold), and the hull (component 3) from `+0x80`. Those are totals
5, 6 and 2 in file order. For a shield generator item it sets strength
and maximum from the item's `+0x58`, the block share from `+0x50` and the
recharge from `+0x60`: the generator's three values in file order are
block share, strength and recharge. The shield's last hit time starts at
0. `Defenses::from_design` ports this.

## Battle setup and auto-resolve (pass 16)

`0x46b480` sets a battle up. It picks the attacking and defending side
from the sides' missions (pass 209, "Battle missions"), then puts the planet
in the middle and its moons on rings around it: the first at 7500, each further one
at (its slot + 1) x 4680, at angles from a seeded random walk. The slot is the moon's
own (`tMoon` slot 13, `0x405eb0`, its `+0x0d`), 1 to 5 with gaps, so Tania's second, in
slot 2, is at 14040 in all 15 recordings. Until network protocol 78 the port took the
moon's place in the list, one too near even without a gap. Each
planet that belongs to a side gets a combat object, and its defenses
are built with `0x520e80`. Ship placement, movement and the AI's
targeting (`tSCAI_*`: shooting, intercepts, group attack, retreat) are
not decoded yet.

Until pass 202 the port fought every battle at one distance. It now
places and moves the task forces ("Where the sides start").

## Finding battles (pass 17)

The turn's find-battles step (`0x4d0a50`) goes star by star. It collects
the owners of the fleets at the star and the owners of its planets. An
empire has a fleet there with a task force that is not away on an Antaran
expedition, or with system ships (star slot `0x14c`). A planet's orbital
ships are not among those: they are the planet's (slot 61). The empires
with a fleet come first in the list, those with only planets after them,
and the first of a pair is always one with a fleet. So two empires that
have only planets at a star do not fight, however many bases they have
(2026-12-29, QA's `kl206.gam`: no row for Tarsin). With fewer than two
empires there is no battle. For every such pair it asks `0x5be180` whether
they are hostile and makes a combat record (`0x188` bytes: a combat id,
the star, a float from the random table, 500 as a fixed value at
`+0xd8`, and one side entry per empire, flagged for a human player).

`0x5be180` says two different empires are hostile when there is no
relation record between them (`0x5b36a0`), or when the record's state is
not 0; for state 1 it checks once more (`0x5b2f00` returning -1 means
hostile). Empires that have met but signed nothing are in state 2 and
fight too; see `diplomacy.md`, which the port follows
(`Diplomacy::hostile`).

**Who fights (pass 190).** The same step fills each side with at most 10
task forces (`0x9055d0`), in the order of the star's list. Each empire of
the side with a system ship there takes one place first, for the "System
Defense Ships" task force that the battle makes for it (`0x46bd90`), which
holds at most 18 of them. The other task forces sit the battle out, and the
bombardment and landing after it (ground-combat.md, "At most ten task forces"). Ships
in reserve are on the empire's own list, not at a star, so they never
fight.

**Allies (pass 191).** For each hostile pair the step asks every other
empire at the star whether it joins. One in a defensive or full alliance
with the first (`0x5be220`) joins it when it is hostile to the second, and
otherwise looks on. Of the rest, allies of the second are asked the same.
Then those who would meet someone awkward stay out: two candidates of one
side who are hostile to each other, and two of opposite sides who are not.
Those who join bring their task forces, system ships and planets, within
the side's 10 places.

**Battles that are one** (`0x473010`, read 2026-12-29). Each hostile pair gives
a battle, and then those at one star with friends on the same side are put
together: the first sides are all one empire or allies, the second sides too,
and all of one side are hostile to all of the other (`0x5be180`). When neither
pair of sides are friends, the same is asked with one battle's sides swapped
(there without asking who is hostile). The later battle's empires and task
forces join the earlier and it is gone; then the search starts again. So two
allies at a star with an enemy fight it **once, together**. The port fought it
twice until protocol 97 (`PastRules::allies_battle_apart`).

Afterwards every empire that lost ships counts them against every empire
of the other side (`0x468970`), and each is told the result with its own
casualties.

`moo3_sim::battle::find_battles` ports the pairs, `joiners` the allies,
`merge` the battles that are one and `ships_at` the limits, with task forces in id order; ships on a lane count only when they
arrive.

The turn now runs it: `fight_battles` fights each conflict with the
provisional auto-resolve, between the two sides' ships at the star,
at an engagement distance of 4500 (where most weapons are at full
accuracy and damage) for at most the battle's time limit (pass 90). A
conflict needs ships on at least one side, ships or a planet on the
other, and a weapon on either; planets fight from pass 94 (below). Destroyed ships are gone and leave their task
forces. Each design's weapons and defenses are worked out once, when
the design is added (`fleet::CombatProfile`).

## Missiles (pass 19)

A missile rack component (`tSC_MissileRack`, built in `0x520260`) holds
its ammunition (`+8`, the rack item's own number), the missile's hull,
armor, shield and warhead stats, a shot count and a reload time
(`+0xa0`). Its case 8 launches: one round of ammunition goes, the rack
is ready again after the reload time x 100, and a missile record (`0xb0`
bytes) is queued. `0x5238c0` turns each queued record into a small
combat ship of its own (task force type 4, `Missile` / `Explode`; type 3
is `Fighter` / `DiveBomb`): a hull, armor and a shield if the record has
them, and one weapon (component 4) with the warhead's stats. The same
query setting as beam fire applies (both fall-off ends doubled at 0,
accuracy x 0.7 at 2 or more). So a missile is a ship that flies at its
target and can be shot at on the way.

The design's warhead has 14 values. Against the `MissileInfo`
`Warheads` columns they are: one not known (it scales with the
missile's size), `MaxAccry`, `AccDisSt`, `AccDisEn`, `NearDamg`,
`FarDamag`, `DmgDisSt`, `DmgDisEn`, `DmgDelta`, two of `ShldPen` and
`ArmrPier` (taken in the order ship weapons use), one not known,
`Multfire` and `FireDlay` (45 seconds for an unmodified warhead, the
sheet's value).

**In flight (pass 193).** A launch puts as many missiles in one task
force as the warhead's `Multfire` times the component's count (rack
`+0x98`, record `+4`), each a ship of its own whose warhead fires once
(shots 1, reload 999,999). `0x5238c0` gives each the rack's hull, armor
(`ArmorVal`, `Deflects`) and, when it has strength, shield (`  ShdStr`,
`  StpPow`, `Recharge`). Those five are the chassis's first extra values,
from its options. So the 800 in every shipped design is armor, not a
speed as first guessed.

* Speed: `0x470440` raises the group's speed to at least 15,000 for
  missiles and 10,000 for fighters, and the object's attribute is 0.2171
  of that (`0x8fcf1c`): 3256.5 and 2171. These are read as distance a
  second: `0x550340` divides a distance by the attribute and leads the
  target by the result.
* A missile goes off within 1700 x 1.5 = 2550 of its target, twice that
  for a planet (`0x550f30`). A fighter group's gun reaches 3400, and it
  stays within 2550 of its target (`0x551f10`; see "Fighters do not
  fight fighters").
* When its target is gone, a missile or fighter takes the nearest ship,
  orbital or planet, and other missiles and fighters only when there is
  none (`0x550ad0`, `0x551a00`).

**Point defense.** There is no special rule for point defense mounts in
the targeting. The fire-at-anything order that every task force and
planet gets (`0x54b230`) first takes the first enemy missile group (kind
4) in the list within 8500 (the square is compared with 72,250,001) and
with nothing in the way, then the first fighter group (kind 3), and only
then its own target or the nearest ship (`0x54aa60`). All its ready
weapons fire at the group chosen. The 8500 is for those with guns only: who has
missiles or fighters to send (`+0x5a`, and the stack's `+0xd8` or `+0xdc`) takes the first group
at any distance, and with none that near the one fired at last is kept while the guns
reach it (`0x54b7d0`).

**In the port** (`battle::{aim, shoot, launch, explode}`): the same order
and speeds, at the one engagement distance of 4500. From there a missile
is in the air only 0.6 seconds, so only the guns that come ready in that
time fire at it; the original also launches from further off. A gun picks
its target anew at each shot rather than about once a second, and a
missile is sent at a random enemy's task force.

## Fighters (pass 20)

A fighter bay (`tSC_FighterBay`, `0x540b30`) has no ammunition. Its case
8 launches and makes it ready again 90 seconds later (`0x5a` x 100). The
launched record becomes a combat ship of task force type 3 (`Fighter`,
`DiveBomb`) the same way a missile does. Its hull is the fighter
weapon's first value (bay item `+0xb0`), and the first warhead value is
the hull for missiles too (rack item `+0x90`, the chassis's first value).
The launch count is the bay's `+0x9c`: for a ship the number of the item it
carries, for a space base its ` NumLnch`. Its `+0xb0` is stat 14 of the
fighter weapons' table, `Visual`: how its shots look.

The battle launches a bay's fighters at once and every 90 seconds. Each
flies in at the original's speed, fires from as far as its gun reaches
(from 2550 until network protocol 64), has its chassis's armor and shield, and can be shot down
from the moment after its launch (pass 193). It never returns to its carrier.

## Planets in combat (pass 18, ported in pass 94)

`0x520e80` builds a planet's combat object. It first picks the owner's
best known item of each kind (by the item's number at `+0x30`): shield
generator, fighter weapon, missile warhead, armor class, missile
chassis, fighter chassis and ship weapon. Missile and fighter chassis
options add multipliers by tag (`Recharge`, `ArmorVal`, `  ShdStr`,
`Deflects`, `  StpPow`). Then for each of the planet's working buildings
(`+0x398`; method `+0x14` says whether it is out of action) it adds a
component by the building's code: `PlnShd01` adds a shield from the best
generator, its strength, block share and recharge multiplied by the
building's `  ShdStr`, `  StpPow` and `Recharge` values; `MisBase1`
adds a missile rack from the best warhead and chassis; the other codes
add fighter bays, armor and beam weapons the same way.

**Pass 94.** The parts in detail (the building's value for a tag is its
`tBuildingBase` slot 0 with a default of 1):

* The best part of each kind is the one with the highest technology
  number (`+0x30`); a later one replaces it only when its number is
  higher. Every known chassis option (`MslChOpt`, `FtrChOpt`), in the
  empire's technology map order, sets `ArmorVal`, `Deflects`,
  `  StpPow`, `  ShdStr` and `Recharge` for missiles or fighters; they
  start at 0.
* `PlnShd01`: a shield component (2 bytes `1`) with strength and maximum
  = generator `+0x58` x `  ShdStr`, block = `+0x50` x `  StpPow`,
  recharge = `+0x60` x `Recharge`.
* `MisBase1`: a `tSC_MissileRack` with 100 launches (`+8`), the missile's
  size `+0x10` = chassis `+0x38` x `UniSpace`, the five option values,
  the warhead's stats with near damage = chassis `+0x40` x `NearDamg` x
  warhead `+0x60` and far damage = chassis `+0x48` x `FarDamag` x
  `+0x68`, shots `+0x98` = the warhead's `Multfire` x ` NumLnch`, reload
  `+0xa0` = chassis `+0x50` x the warhead's `FireDlay`.
* `BeamBase`: a `tSC_Weapon` from the best ship weapon, each of its
  stats (`+0x58` to `+0xb0`) times the building's value of the same name
  (`MaxAccry`, `AccDisSt`, `AccDisEn`, `NearDamg`, `FarDamag`,
  `DmgDisSt`, `DmgDisEn`, `DmgDelta`, ` ShldPen`, `ArmrPier`,
  `FireDlay`), shots `+0x58` = `MultFire` (the building's, not the
  weapon's), and `+0x6c` = round(`0x5a6f90(14, weapon number)`).
* `SpaceBas`: a `tSC_FighterBay` the same way from the best fighter
  weapon and chassis (chassis `+0x38`, `+0x50`, `+0x58`, `+0x60`),
  `+0x9c` = ` NumLnch`; the planet is flagged as having fighters
  (`+0xd8`, `+0xd9`).
* Last, a hull (component 3) of 15 x the best armor class's `ArmorVal`
  (`+0x38`), or 1000 with none; the planet's `+0xb8` keeps it, and
  `+0xc0` too when a weapon building was found.

`crates/moo3-sim/src/planet_combat.rs` ports this (`Arsenal`,
`combatant`); `battle::fight_battles` adds each side's planets at the
star after its ships.

**Pass 192.** The results (`0x468970`, record kind 2) keep one thing of a
planet's battle: when it was beaten, each of its `PlnShd01`, `MisBase1`,
`BeamBase` and `SpaceBas` buildings is marked destroyed and not working
(slots 9 and 6), and the owner counts them as `Hull Size` losses against
every empire of the other side. Ported as `planet_combat::lose_bases`; the
bases go at once rather than at the planet's next turn. No other building
is touched. Not ported: buildings out of action, `DmgDelta`,
the stat-14 value, a fighter base's launch count (one fighter a bay until protocol 57, as
for ships), and the planet's flags.

## The real-time battle (pass 90)

**Stages.** Each combat (`0x188` bytes, the record find-battles makes)
has a stage at `+0x28`, which the space combat game state's frame
(`tGameStateSpaceCombat` slot 5, `0x4d9f00`) moves on through
`0x472380`:

1. Set up (`0x46bf70`): place the planets (`0x46b480`, pass 16) and each
   side's task forces (`0x5256d0`, or `0x524f00` for the other side),
   set side 0's empire at `+0x70` to 1 and side 1's at `+0xc0` to 2, and
   start the AI. In a multiplayer game this waits until enough combats
   are ready (`0x97a08c`).
2. One frame on.
3. Wait until every side has said it is ready (`0x46c390`, flag `0x10`
   of the side's player entry).
4. Fight, every frame, until either side's `+0x182`/`+0x183` is set:
   the AI thinks for each side this machine runs (`0x545710`), the
   attacks are worked through (`0x46d1f0`), and the ships move
   (`0x532de0`).
5. Clean up (`0x46ec80`, `0x46ea70`) and move to 6.

The ships fight in **stacks**: a task force's three rings (`+0x48`, a
`0xc`-byte list each) hold stacks of identical ships with a count
(`+0x20`) and a count lost (`+0x2c`). A hit that destroys a ship takes one
off the count.

**Attacks.** Shooting is a protocol between the two sides' machines,
kept as attack records (`+0x17c`) and sent as `tSCD_CoordinateCombat`
events (`0x46ce50`, `0x46cf20`, `0x46d890`; handlers `0x53e1c0`,
`0x53e2b0`, `0x53e350`, `0x53e400` for kinds 0 to 3):

* Kind 0: the attacker's AI opens an attack (stage 0): attacking and
  target task force, their positions and layers, the distance, and how
  many ships of each are in range.
* The target's machine answers with its own positions and the distance
  (`0x46d700`, kind 1), and the attack moves to stage 2.
* The attacker's machine then resolves it (`0x46f1f0`): every stack with
  ships fires each weapon that is ready (`tQuery_ReadyToFire`) at a
  random stack of the target task force (`0x46f660`; or `0x46fe40`, a
  variant), at the attack's distance, and the hits are applied and
  counted (`0x470a30`). Kind 3 sends the outcome; stage 4 deletes the
  attack.

Every random roll uses the global generator, and the clock is the
machine's own time in hundredths of a second (`0x76c1d0` x 100), which
is why real-time battles were hard to keep in step between machines.

**Shooting** (`tSCAI_Shooting`, built by `0x54de80` for each target of a
group attack, `0x548f80`): its slot 1 (`0x54e730`) runs every frame.
It shoots every 1.5 seconds (`+0x3c`), plus a jitter: a third of the
period, turned into tenths and plus one (`0x90d85c`, `0x90d860`,
`0x90d854`), so a random 0 to 5 tenths of a second either way (a coin
flip, then a roll below 6). When it is time, it measures the distance
between the two task forces in the plane, less 1000 when the target is
a planet (`0x90d8b0`, never below 0), and shoots when that is within the
attacker's range (`+0x78`) and nothing lies on the line between them
(`0x54e3e0`: objects of type 100, through `0x5aef10`). A task force with
indirect fire (`+0xd8`, or launchers at `+0xdc`) also shoots indirectly
(missiles and fighters) whatever the distance. Shooting stops when
either task force is gone or away (`+0x1e`, `+0x20`; see "Retreats").
The ticks are the same whether anybody plays the battle or not, and a new
shooter's first comes at once. Every ship's ready weapons go off, each at a
random ship still there of the target.

**Anything in range** (`tSCAI_FireAtAnything`, `0x54b9a0`). A task force
has two shooters: the one above, at the enemy it was sent after, and one at
whatever this order picks. It looks every 5 seconds, or every second in a
battle somebody plays (here is the five seconds these notes once took for a
rate of fire). Its first look (flag `+0x48` still 0) picks nothing and only
makes a shooter with no target (`0x54b710`); see "The first look" below. Every
later one picks: missiles within 8500 of it, then
fighters, then the target it has while that is alive, in range (without the
1000 a planet is let off) and in clear sight, then the nearest task force,
the nearest orbital, the nearest planet (`0x54a850`, `0x54aa60`,
`0x54b7d0`). One with launchers or fighters takes the last three at any
distance. The shooter keeps its time when its target changes (`0x54b620`).

**The computer's goal** (`tSCAI_DestroyEverythingActionGoal`, slots 2
and 3) gives each of its task forces a fire-at-anything-in-range order
(`0x54a5d0`; one flag is 0 for task forces of kinds 2 and 3, `+0x1b` or
`+0x1c`, and 1 for the rest), its orbitals orbital movement (`0x54f560`), and a
detection AI (`0x5522b0`). Slot 3 also gives task forces of kinds 2 and
3, and any its slot 9 turns down (`0x5430d0`: one with no estimated
damage at 1700, such as colony ships), indirect fire and carrier attack
(`0x54bb20`), and the rest a group attack together (`0x546680`). The
kinds are the task force's mission (`MissionShips`): 2 is indirect fire
and 3 is carrier. See "Indirect fire and carriers" below.

**The time limit** (`0x46caa0`): the game's space combat timer
(`0x97a030`, chosen in the lobby in minutes, 5 by default, or no limit,
kept as seconds or -1). A combat that no one plays (`+0x2b` unset) has
half of it as a float, raised to 120 seconds when below: so 150 seconds
by default, and 120 with no timer (-1 / 2 is below 120). A played combat
has the whole timer, or no limit. When the time is up the combat ends
(`+0x1a4`, `+0x1b5`).

**A battle's clocks** (2026-12-29). The main loop moves three on before each picture
(`0x461c50`): `0x9c7098` by all the time gone by (`0x76c140`), `0x9c5d28` by at most 0.1
seconds (`0x76c170` with `0x8fc108`), and `0x9bff18` like the first, set to the host's now and
then in a network game (`0x4a5f10`). A battle with a person in it (`0x46b380`) gets all three
(`0x46c203`, `0x5301c0`: `+4`, `+8`, `+0xc`). Its rules, flight and time limit go by the first
(`0x46caa0`, `0x532bc0`), so a slow computer's battle jumps but never slows down; the shots and
explosions as drawn and VICTORY! growing in go by the second. One without a person has a
clock of its own, 16 times as fast, or 128 (`0x46c296`, `0x46c2b9`; `0x532b50`).
In the port a watched battle goes on by all the time gone by too (`battle_view::goes_on`; at most
0.25 seconds a picture until 2026-12-29, which was slow motion below 4 pictures a second). Its
own, in a game played alone: a gap over 10 seconds, a computer that slept, does not count, nor
does putting the turn in place that was played again for an order. The camera goes at most
0.25 seconds a picture.

**In the port** (`battle::time_limit`, `GalaxyConfig::combat_timer`,
kept in `Fleets::combat_timer` and hashed): auto-resolved battles stop
at half the timer, at least two minutes. The resolver keeps its own
firing (every mount when ready).

**In a save**: the timer is the first of the header's settings (`+0x20`),
in seconds; the loader `0x4b19b0` copies it to `0x97a030`. START NEW GAME
(`0x4538b0`) makes it from its minutes times 60, and `0x453a20` and
`0x46caa0` take -1 as no limit. The port reads it with an imported save
(`import_game`), in minutes. A port save keeps the timer in its own
settings, so one made from an import before this was read keeps its 5
minutes and still plays again to the same game.

## Where the sides start (pass 202)

`0x4762d0` (the last step of stage 1, `0x46bf70`) places the task forces.
Earlier notes said the placement belonged to the 3D scene; it does not.
A task force keeps its own place at `+0xd`, `+0x11` and `+0x15` (floats,
the plane and the height, always 0 here). The map runs from -68000 to
68000 both ways (`0x54f0f0` keeps every target inside it).

**The distance.** Every task force's longest range is estimated
(`0x5a7ef0`): 40 bands of 1700, and the answer is the far end of the last
band where it would do any damage. The longest of all task forces on both
sides, times 1.25, and between 5000 and 60000, is the starting distance.
With no range at all it is 5000. When an owner byte (`+0xc`) is 32, the
range is used without the 1.25 and the floor; the top of 60000 still
holds.

**The directions.** One roll of 0 to 7 picks a compass direction: 0 is
+y, 1 is +x +y, and so on clockwise. A diagonal is not shortened, so it
is 1.41 times as far out.

* *Both sides marked as holding a planet* (side `+0x38` and `+0x88` of
  the combat, set to 3 by `0x46b480`): each side starts at half the
  distance from the middle. The second side's direction is the first's
  plus 5, 4 or 3 (a roll of 0 to 2), so opposite or an eighth off it.
* *One side holds the planets:* its task forces stand in a ring 4675 from
  the star, evenly spaced. The attacker starts at the whole distance. If
  that is within 14400 of one of the points collected from the planets,
  it starts 3400 further out.

**In a side.** The task forces come in the order they are made in: those of
the battle by id (`0x46bf70`), and only then each empire's system ships
(`0x46bd90`). The port had the system ships first until network protocol 67
(`line_up`, `PastRules::system_ships_first`). The first takes the side's spot. The others go
left and right of it in turn, 3600 apart. From the sixth on they form a
second row, 3600 further out and 1800 to the side.

When a setting (`0x97a11f`) is on, the sides are just laid out in lines;
what sets it is not traced.

**Movement.** Each frame (`0x532bc0`) a task force turns toward its
target at its turn rate (`+0x3c`, in 8192nds of a circle) and moves along
its heading at its speed (`+0x40`), both per second. The ships keep their
places in the formation around it (`tSCD_FormationManuvering`). The
path finder (`0x5afe00`, see "The ways task forces fly") knows each planet as a circle of
1000 plus 5 for each point of its size value (`0x5af4d0`).

Both come from the task force's slowest ship (`0x520000`, the design's
`+0x88`, the sub-light speed it was built for): it moves at 0.2171 of
that a second and turns at twice what it moves (`0x46c410`).

**Who attacks whom** (`tSCAI_GroupAttack`). The task forces of a side that
are not on indirect fire or carrier missions attack together. Their
targets are the enemy's task forces, and after them in the same list its
orbitals (kind 5) and its armed planets; with no task force, the orbitals
alone, and with none of those the planets (`0x5438c0`). Attacker `i` takes target `i` modulo the
number of targets, both in order. The game rolls two coins to choose
between ten ways of sharing out the targets, and then clears both
(`0x546dbc`), so the other nine are never used. When a target is gone,
those that were after it are shared out again.

**Where an attacker goes.** It picks the distance at which it does best
(`0x5a8010`): of the 40 bands, the one where its own estimated damage
over the target's is highest, the nearest of equals. Where only the
target does damage the ratio is 0, and where only the attacker does it is
999999, so a task force that outranges its target stays just out of its
reach. The distance is the band's number (from 0) times 1700, at least
1700, and 50000 when no band is any good. It is worked out once for each
attacker (`+0x7c`, `+0x82`).

It then goes to the place that far from the target, at an angle to the
target's heading that is rolled between 3072 and 5120 of 8192 (2754 to
5462 for every second attacker on the same target); up to four times the
range rolled in moves on by a quarter circle when a planet is in the way of
either end of it (`0x548d00`, `0x548e50`), and while both ends are clear it
rolls until the place itself is.

**The places around a target** (read 2026-12-28: `0x54a400`, `0x546cb0`,
`0x547fb0`, `0x5492c0`, `0x5490e0`). A group takes a step every 2.5 seconds in a
battle somebody plays or watches and every 5 in any other, a third of that more
or less, the first one at once. Every second step all places are rolled anew, so an
attacker's angle changes about every 5 seconds. When a target is gone, that step
shares out only those that were after it, and their places come after those already at
the new target. At each step the attackers, in order, then choose a place at their
target. A place is not kept for the one it was rolled for: the choice goes by
how far the sum of all places up to each is from the target's own place on the map, which
means nothing. So one may get the distance that is best for another, and in the
recordings two swap 1700 and 13600.

**Where it makes for** (`tSCAI_Intercept`, `0x5505d0`, `0x54fd40`). It looks
as often as the group steps. It keeps its goal only while the target moves, it is
within its distance of the target and at least 1700 from the goal. Otherwise the goal
is the place given to it (`0x54fe50`) if that is on its own side of the target
and it is no nearer than its distance. If not, it is the place that far from the target
to one side, seen from where it is (`0x5500c0`), or the given one,
whichever is nearer to it. The code means to try the other side too, but takes
a number less than nothing for a very great one there.

**The ways task forces fly** (`0x54f0f0`, `0x54ef70`, `0x5afe00`, `0x5b0150`,
`0x5b0680`, `0x5adf20`; read 2026-12-28, checked against twelve recordings). In a battle
nobody plays or watches they fly straight at the goal. In any other they
plan a way over cells of 600, as fighters do, every 2.5 seconds, a third more or less:

* planets and moons close the cells within their circle and make those up to 1000 further
  out cost 100 more; every other task force, of either side, closes those within 1200
  and makes those within 1800 cost 90 more;
* a task force is nothing to go round if it moves, as fast as this one, facing within
  991 of 8192 of the same way;
* the straight line is looked at first, and there every task force counts, at 1800;
* where a task force stands in the way is where its *ships* are, taken together, a second
  behind it on the move (`+0x26`, see "The ways fighters fly"). When the first ways are planned
  nobody has worked that out, and all seem to count as at [0, 0]: nobody goes round another then
  (6 of 6 recorded first ways with a force in line are straight, 218 of 225 later ones are
  not). Where `+0x26` is first set was not read;
* every second plan uses the cells of the one before it, and what was closed then
  stays closed. That plan does not start its way anew either: the force flies on to where it
  was going and counts its places from there. This is why the ways recorded jump;
* a place is reached within 100, and only at the last of them does it slow down. When the
  target is lost it flies on to the place it was going to.

**Turning at the start** (`0x532a90`). A battle starts everyone with a heading
of 31937, which is not brought back into the circle of 8192. The sum for how far
there is to turn then comes to less than nothing, and the new heading is taken as
it is: whoever moves first faces its goal at once. After that headings run
from -2048 to 6143, or past it as they turn, and all is as it should be.

**In the port** (`moo3_sim::{battle_map, battle_ways}`, `battle::{Ground,
attack}`): as above, in fixed point, with a step of a tenth of a second. Until
network protocol 79 (`PastRules::forces_keep_places`) an attacker kept the first
place it was given, everyone turned in an arc as the battle began, and task forces
went round planets alone. At Tania with the enemy in the east our fleet then lasted
32.9 seconds (96 dice, 13 of them from there), and now 33.8; in the
one recording of its last hit from there it lasts 34.1. What is simpler or a guess:

* what a person orders and orbitals still use the older way finding
  (see "Ways around the planets"). Cover orders did too until network protocol 87
  (`PastRules::covers_apart`), and task forces were in the way where they are themselves, in
  the first ways too ([plan](../plans/8.1-fleet-lasts-at-tania.md));
* all ships of a task force are at its one place, and fighters fly from
  where their carrier is.

## How the computer's fleets fight (row 8.1)

Beside the shooting, targets and goal above, read for `battle/tactics.rs`:

**What is on the map** (`0x46b480`). A battle is at one planet: that planet
stands in the middle with its moons around it, and no other planet of the
system is there. The planet is made gone (`+0x1e`), and `0x520e80` brings
it back only for a working `MisBase1`, `BeamBase` or `SpaceBas`. So a planet
without one is no target and holds nothing up, and one with one is a
target and keeps the battle on until its hull is gone.

**Orbitals** (kind 5, `0x523300`) are there only in a battle at their
planet, up to three each at the planet and its moons. Each circles it, 1.6
times (its size x 17 + 1000) out, through 25 points, looking every 5 seconds
or so whether it is within 100 of the next (`0x54fa20`). They fire at
anything in range and never chase.

**System ships** (`0x46bd90`, `0x525970`) are one ordinary task force for each
empire. It attacks as any other does, but cannot retreat (`+0x1d`).

**A space base** sends out ` NumLnch` fighters at a time, 70 in the
game's rules (`0x540b30` case 8, record `+4` from the bay's `+0x9c`), and a
missile launch is as many missiles as it has shots, each with a hull of its
own (`0x5404a0`). The port had one of each.

**Launches at missiles and fighters.** A shot at anything, incoming missiles
and fighters too, also sends out the shooter's ready fighters and missiles
(the last lines of `0x54e730`, whatever the distance; `0x46fe40` launches
unless the target is gone by then). They go off at the group they were sent at, and
when that is gone they turn on the nearest task force, orbital or planet
(`0x550ad0`, `0x551a00`). This is how a carrier or missile ship that a person
holds in its place still fights: its order spares missiles and fighters for
targets in range (`+0x5a` is 0 for missions 2 and 3, `0x5434e0`), but the
planet's own fighters come to it, and its answer goes on to the planet.

**Fighters do not fight fighters** while there is anything else to go for. At
its first look a group whose target is of kind 3 or 4 turns to the nearest
task force, orbital or planet it sees (`0x552040`, `0x551a00`), and so do a
computer's missiles (`0x551380`); a person's missiles keep to their target.
The group fires with a shooter of its own (`0x54e730`), so all together and
only every 1.5 seconds or so, once its weapon's 2.5 seconds are over: about
every 3 seconds. It fires from as far as its gun does any damage (`+0x78`,
3400 for every fighter weapon), and flies on to within 300 of its target.

**Watched in the running original** (2026-12-27): QA's save
`qaB_landing_orig_t202`, Pinell under Control Combat with no orders, four times,
read out of the game's memory. Seconds from the battle's start:

| | 1 | 3 | Port | 2 | 4 | Port |
|---|---|---|---|---|---|---|
| Our fleet starts | (corner) | corner | corner | side | side, 24650 off | side |
| The base's 70 fighters leave | 1.8 | 1.7 | 0 | 2.0 | 2.6 | 0 |
| Our fighters answer (in the port, our first shot at them) | 16.2 | 13.2 | 12.0 | 9.1 | 13.6 | 7.1 |
| The base's are all gone | 23.1 | 18.7 | 19.6 | 13.9 | 17.5 | 12.3 |
| First hit on the planet | 27.8 | 26.5 | 24.6 | 19.1 | 23.6 | 16.3 |
| Its hull is gone | 40.6 | 40.2 | 37.2 | 31.3 | 38.1 | 29.6 |
| The battle is over | 41.9 | 44.2 | 38.5 | 34.2 | 39.5 | 32.3 |

The port's are the means of 8 dice from a corner and 4 from a side; all 12 run
from 28 to 49 seconds, 36 on average, and by the rules before from 27 to 47, 34
on average. (A corner is 1.41 times as far off as a side; where run 1 began was
not read, only that its first shot came as late as from a corner.) What is left
of the difference is there from the start: nothing leaves a base in the first
second and a half (next).

**The first look** of a fire-at-anything-in-range order (`0x54b9a0`) picks no
target. It makes a shooter with target -1, which keeps its own time from then on:
every 1.5 seconds, half a second more or less (`0x54e730`), and does nothing
while it has no target. The second look comes a second later, or 5 seconds later
when nobody plays or watches, with up to a third of that more or less, and hands
the shooter its first target (`0x54b620`). The shooter fires at its next moment.
So a base launches from 1.0 to 3.3 seconds into a battle somebody watches, 1.6 on
average, by the code. An order by a person makes a new fire-at-anything order,
which waits the same way again. Group attacks and cover start at once: theirs is
a shooter with a target. One whose target is gone is replaced by a new one, which
fires at once.

In the running original Pinell's base launched 1.78, 2.03, 1.73, 2.57, 2.98,
1.23, 1.73, 1.55, 1.86, 1.98 and 2.03 seconds in: 2.0 on average. The third of a
second more than the code's own times gives is not explained.

**A wing on its way** is in plain sight in the original too. All 70 fighters fly
as one group, evenly spread over a square that reaches 200 units each way from its
middle, straight for the task force at 2171 a second. The camera starts at the
player's fleet with the planet out of the picture, so the group shows only when
it flies in, 8 to 10 seconds into the battle.

That is so when the way is clear and the task force is in sight; see "The ways
fighters fly" for the rest.

**Fighters over their target** (`0x5297a0`, `0x532a90`, `0x532a10`; read and
measured in a running copy 2026-12-27). Each fighter has a spot of its own from
the group's middle. Every 0.2 seconds (`0x90c6c8`) it jumps by up to `N` along each
axis at random, and is kept within a square reaching `R` each way. On the way `N` is
20 and `R` 200; within about a second's flight of the target (2180 units at Tania)
they are 2000 and 2000. The fighter turns to its spot by up to 6400 of 8192 a
second and flies at it by its distance from it a second. So a wing opens out all
round the fleet and criss-crosses it, and its beams come from every side. In the
port: `moo3_client::swarm`, with ways worked out once and shared.

**A retreat** (`0x5423f0`, `0x546290`) ends the task force's other orders
(`0x544c90`), its shooting among them, and sends it straight ahead for
its fifteen seconds.

**Nobody can do harm** (slot 8): the battle ends without a winner, before
that look's retreats are weighed.

**In the port** (`battle::tactics`, since network protocol 57; an older
save's turns still play by `PastRules::guns_fire_when_ready`). As above, with
these simplifications: a person's missiles sent at incoming missiles or fighters
meet them near the one that sent them; a fighter whose target is gone
flies to the nearest enemy from there; the time a planet's moons have been
turning is rolled. Until network protocol 58 racks and bays launched only at task
forces, orbitals and planets (`PastRules::launches_spare_incoming`). In
QA's save `qaB_landing_orig_t202`, Pinell under Control Combat with no orders,
the port then ran to the time limit and lost ships to the space base's fighters.
Now it is a victory with nobody lost. Until network protocol 64
(`PastRules::before_wings`) every hit did all its weapon's damage, fighters fought
the ones they were sent at first and fired at their recharge from 2550, and a
battle ended with a side's last ship or planet, not at a look. Against the
original's saves (`battle_compare`, 12 dice; `MOO3_BATTLE_LAST=1` plays the rules
before) nothing got worse: of the long game's 2238 battle stars ships match at
1648 (1648 before), survivors at 1899 (1895) and bases at 2090 (2091); of
`saves_install_2026-12-23`'s 365 at 142, 271 and 344 (142, 269 and 342). Pinell
ceded is still won with nobody lost (12 of 12), and Atria under Assault Planet too
(6 of 6).

Until network protocol 67 (`PastRules::fires_at_first_look`) the first look picked
a target and its shooter fired at once. With the wait, Pinell with no orders takes
31 to 44 seconds over 12 dice, 38 on average (36 by the rules before with the same
dice), and is still won with nobody lost in 12 of 12, ceded too. Against the
original's saves nothing got clearly better or worse: of the long game's 2238
battle stars ships match at 1656 (1648 before), survivors at 1897 (1899) and bases
at 2093 (2090); of `saves_install_2026-12-23`'s, with 48 dice, 1472: 592, 1080 and
1379 (578, 1087 and 1386). With system ships last in both, the long
game's are 1657, 1899 and 2085 (1650, 1904 and 2084).

**Firing at recharge** (cthis, 2026-12-27). `tactics::Firing` has a second
way, `Recharge`: each weapon fires as soon as it has recharged, fighters' too, with all
the rest the same. A game of the original's fights by `Ticks`, as the original, and one of
version 1.3 by `Recharge` since network protocol 171 (`GameState::firing`, plan row 10.6,
[plan](../plans/fire-at-recharge-1.3.md)); version 2.0 keeps it (row 11.4). It is not
something left to resolve. At recharge a shooter's next moment is the earliest at which any of its
weapons has recharged, or a quarter of a second on where one is ready and could not fire; the first shot
comes with the first target, not at a tick; and how often targets are chosen stays the original's.

**Against the original's saves** (`battle_compare`, each turn played with 4
dice): of the long game's 746 battle stars, ships match at 557 (524 before),
survivors at 631 (608) and bases at 696 (694); of the 243 of
`saves_install_2026-12-23` (8 dice; 97, 177 and 224; before 89, 171 and 223).
Pinell IV loses its space base with every dice tried, as the original's did.

## Who hides, and who is seen (row 9.68)

The scouts that visit the player's home in the `recur81` autosaves (turns 30
and 35) got away in the original and were destroyed in the port, before their
fifteen seconds were over. That was not detection, which does nothing in a
battle nobody plays or watches. It was their orders, and where the player's
system ships stood.

**How often they get away.** Both saves played in a copy of the original
(2026-12-27), ceded, with other dice in the save (the three seeds of its
`GAMMGRSV` record): the scout is alive in the next autosave in 10 of 11 games
from turn 30 and 11 of 11 from turn 35. The finished row says VICTORY and 0/1
all the same. In the port they get away in 351 of 400 dice since network
protocol 67, and in 125 of 200 before, when the system ships stood opposite the
scout and not 7200 to the side.

**Who hides.** The goal (`0x544340`) gives a task force of mission 0 or 1 a
group attack, and one of mission 2 to 7 the cover order (`0x54bb20`, below):
not only missile ships and carriers but scouts (4), transports (5), colony
ships (6) and outposts (7). The port sent those at the enemy.

**Which way they face.** Every task force starts with the heading `0x1000`
(`0x46c410`), half a circle in the units headings are kept in. It is given to
`0x531250`, which takes radians, so it comes out as 7361 of 8192 for all.
The port had them face the star, and planets +y until network protocol 78. A retreat runs straight ahead, so this
matters to who gets away.

**Detection** (`tSCAI_DetectionAI`, ctor `0x5522b0`, tick `0x552740`, test
`0x5523d0`). Each side's goal gives every enemy task force, orbital and
launch of missiles or fighters (`0x470440`) one of these; planets have none.
It returns at once with `disableFogOfWar` (`0x97a11c`) set, or in a battle
nobody plays or watches (combat `+0x2b`).

* Everything starts out seen (`+0x21` = 1). Every 10 seconds (`+0x30`), with
  the jitter the shooters have, it is looked at again. The first look is due 10
  seconds or so after 0 by a clock that is long past that when a battle starts, so it
  comes at once. Read out of the running game at Tania: the task forces within the first
  0.1 seconds, each launch within 0.02 of its start. From a far corner
  most of the enemy is out of sight from the start, fighters too, and a missile base then
  fires at the ships it does see. Until network protocol 73 the port's first look came 7 to
  13 seconds in (`PastRules::before_reaches`).
* Every object on the looking side's list has a try, even one that is gone, and
  so has what it launched. `0x46b480` puts the planet and each of its moons on the
  list of whoever has the planet, so **moons keep a lookout**, whether or not the
  planet itself is armed or still there. Nobody's planet and moons are on side 1's
  list with the owner 0xAA, and those are passed over. The
  chance is 75% plus, within 8500, `table[min(15, (8500 - d) x 0.002)]` percent
  (`0x90d8cc`: 1, 2, 3, 4, 7, 10, 13, 16, 19, 23, 27, 31, 35, 40, 45, 50), and
  past it 1% less for every 500. One success is enough.
* The 75% is meant to be weighed with the looker's sensors (`OffTgtRg`) and
  the target's ECM or cloak (`DefTgtRg`), but both always come out as 1:
  `0x520260` counts a part's modifiers down with `while (--n > 0)` and so
  never takes the first, and these parts have theirs first. In a game of 1.3
  they count ("Sensors, ECM and cloaks").
* What is not seen is left out when a target is chosen (`0x54aa60`,
  `0x54b230`), aimed at from cover (`0x54dbe0`), fired at (`0x54e730`; the
  shooter's time goes on) and intercepted (`0x550ad0`, `0x551a00`,
  `0x549ac0`). A group attack's list (`0x5438c0`) does not ask, so task forces
  still go after an enemy they do not see.
* On the screen an enemy out of sight has no ships, name (`0x4d65d0`) or
  health bar (`0x4d85b0`).

**In the port** (`tactics::{look_out, detection}`, `Film::unseen`,
`Spot::seen`, `View::sees`): as above, for network protocol 63 on
(`PastRules::scouts_attack` keeps the rules before). The port's own: how far a
missile or fighter is from an onlooker is taken as elsewhere in the port, at
most what is left of its way and then on from its target. Someone
who watches without a side in the battle sees everything. Since network protocol
78 the moons look out as well, and missiles and fighters look for each other
(`PastRules::moons_keep_no_lookout` keeps the rules before).

**What the moons do at Tania** (2026-12-28). A planet's base launches at its first
looks if it sees anybody, and else about 10 seconds later. With the enemy in a far corner the
planet, the fleet and two moons see it by the first look far more often than the first two alone. The
original's base launched within 4 seconds in 10 of 12 such battles; the port's in 19 of 49 dice before
and 30 of 49 now. From the four straight sides both always did. Once out, the
fighters last as long in both: plan `../plans/8.1-planet-fighters.md` has the table.

**Against the original's saves** (`battle_compare`), at network protocol 63. The two scouts of
`recur81` got away in 26 of 48 dice (0 before), and of that folder's 24 battle
stars (3 turns, 8 dice) ships match at 15 (8 before). Of the long game's 746 (4
dice) ships match at 558 (557), survivors at 631 (631) and bases at 694 (696);
of `saves_install_2026-12-23`'s 243 (8 dice) at 97, 179 and 226 (97, 177 and
225). With 12 dice the long game's ships match a little less often, 1647 of
2238 (1663). Nearly all of that is two battles of a lone scout or colony ship:
here it now gets away more often than not, and in the original's one throw of
the dice it did not (turn 41 at star 90, turn 95 at star 22). Pinell IV still
loses its space base, Pinell held with no orders is still a victory with nobody
lost (8 of 8 each), and Atria under Assault Planet is won (6 of 6).

### Sensors, ECM and cloaks

Read for plan row 10.8 (2027-01-01), which has them count in a game of 1.3 since network protocol 180
(`GameState::range_parts_count`, `Design::range_parts`; [plan and figures](../plans/sensors-cloaks-1.3.md)).

**What a hull holds.** `tSC_Hull` has five multipliers, all 1 at first: `OffTgtRg` (`+0x18`), `MaxAccry` (`+0x20`),
`NearDamg` (`+0x28`), `FarDamag` (`+0x30`) and `DefTgtRg` (`+0x38`). `0x520260` goes through the design's items but
the first, which is always the empty space, and through each one's modifiers but the first, the bug. An item multiplies once,
however many of it there are; different items multiply each other. The hulls of missiles and fighters (`0x5238c0`) and of
planets (`0x520e80`) keep the five at 1.

**Seeing** (`0x5523d0`) asks each ship still there (`0x5a8500`, the hull's case 6). A task force looks with its smallest `OffTgtRg`,
at most 1, and is seen by its largest `DefTgtRg`, at least 1; one that is gone has 1. The 75% becomes
`min(1, 0.75 / (OffTgtRg x DefTgtRg))`. What is added near by and taken off far away goes by the true distance.

**Hitting.** `0x46f660` picks a ship for every ready weapon and asks its hull for `DefTgtRg` (`tQuery_DefensiveRangeModifier`, case 0,
`0x53f799`). The distance times that decides the chance and the damage. Whether a gun is ready and reaches (case 3) goes by the true
distance, so a gun can fire with no chance at all.

**`OffTgtRg` never helps to hit.** The hull has an answer for a shot (case 4, `0x53f7f9`: the distance times `OffTgtRg`, and the accuracy and the
two damages times theirs) and one for the computer's estimate (case 5, `0x53f7af`). But the shot is sent to the one gun that fires
(`0x5a7d90`), and the estimate to the components from the fifth on (`0x5a7dd0`), so the hull hears of neither. Counting the first
modifier would not change that. In 1.3 the port uses the hull's answer for a shot. There only the best part of each kind
counts, and by the eighth root of its figure (`RANGE_PARTS_HALVED`): at full strength every cloak wins an even fight.

**What the computer knows of it.** Its estimates (`0x5a7ef0`, `0x5a8010`, `0x5a7e30`) and the distance it keeps leave these parts out. Its designs do take
them: the sensor or ECCM with the smallest `OffTgtRg` that fits in half of the free room, and ECM or a cloak by `DefTgtRg`.

## Indirect fire and carriers (pass 214)

`tSCAI_IndirectFireAndCarrierAttack` (built by `0x54bb20`, slot 3
`0x54dd10`) runs for a computer's task force of mission 2 to 7. It looks
again every 5 seconds (`+0x38`), moved each time by a jitter as the
shooting's is (a coin flip, then 0 to 17 tenths of a second). Each time:

1. **Its aim** (`0x54dbe0`): the nearest of its targets that is
   not gone, away or unseen. The list has the enemy's task forces, orbitals
   and armed planets together: `0x5438c0` and `0x544340` join the three
   (`+0x60`, `+0x6c`, `+0x78`) before they make the order. A shooting order (`0x54de80`, made with its
   indirect flag set) fires at it whatever the distance; `0x54c2e0`
   makes a new one when the aim changes and else points the old one at it.
2. **Where it goes** (`0x54be60`): where it is hidden best, or, when
   there is nothing to hide behind, a place rolled at random: each of x
   and y is a roll below 45333 less another (`0xb115`).

**One side after the other.** `0x46caa0` steps side 0 and then side 1, each
by `0x545710`: its goals, its task forces' orders (cover and group attack),
then in the order they were made its looks at who *of its own* is in sight and
its shooters. So side 1 chooses and fires by what of side 0's is in sight now, and
side 0 by what of side 1's was the step before. It matters at the first step, when everybody
starts in sight: at Tania the enemy is side 1, and from a far corner our fleet is
mostly out of sight before its carriers choose. They then take the planet and
launch at once: in all 36 recordings from a corner five groups are out at the
first reading, whether the fleet is in sight or not. Until network protocol 138
(`PastRules::covers_before_looks`) the port let both sides choose first and
took task forces before planets, so carriers far off launched at nobody for five
seconds ([plan](../plans/8.1-carriers-launch-at-once.md)).

**The cover map** (`0x54c5f0`). Everything in the battle but itself
counts. Its side's other task forces (not of kinds 3 and 4 of field
`+0x1a`), and the planet with its moons unless an enemy has them, are what it can hide behind;
the enemy's task forces that would do damage at 1700 (`0x5a7e30` with
1700, `0x6a4`), and the enemy's planets, are what it hides from. With
nothing to hide behind it wanders. Otherwise the box around everything,
3400 wider all round, each edge past 68000 set to 60000, is cut into
cells of 600 (`0x90d890`), from the corner rounded to the cells. Its
diagonal is how far a shadow runs.

**Shadows** (`0x54cdc0`, `0x54d020`, `0x54d2d0`). For each threat and
each thing to hide behind: the way from the threat to it, and a strip as
wide as it (1200 for a task force, `0x4b0`; for a planet 1000 plus 5 for
each point of its size) starting `width + 600` behind it, from its two
corners out along the lines from the threat as far as the diagonal, the
corners on the cells and kept within 60000. Every cell in the strip
(`0x54d910` lays it out in rows) gains 1, or 10 behind a planet or moon nobody in the battle
owns (owner `0xaa`); behind one its own side has, 1. A cell is
a byte, so it wraps. The first cell to come out above all others is where
the task force goes (`0x54c030`, kept on a movement order `0x54ece0` and
pointed again by `0x54c1f0`). It is one order all along, flown as in "The ways task forces
fly": a new goal does not start the way anew.

What comes first matters, for the first cell wins. Threats and things to hide behind go in the order of
the game's lists: task forces, planets and moons, orbitals, system ships. A strip's lowest corner is looked
for in the order near left, near right, far right, far left, so of two far corners cut off at
the same edge the right one counts. With both, all 81 recorded first goals of the carriers at Tania
come out; the port had them wrong until network protocol 87 when the enemy started in the south.

**In the port** (`battle_map::{Cover, Map::hide}`, `battle::cover`):
`CombatShip::cover` marks a ship whose task force has mission 2 to 7,
and its piece gets cover orders unless a person leads it. The aim,
the 5 seconds with the jitter, the map, the shadows, their weights and the
wander are as above, in whole numbers. Missiles launch at the aim first,
as they do at a led task force's target, and its guns prefer it when it
is in range. The port's own:

* the threats are the enemy's pieces with any range at all;
* the jitter's rolls use the battle's own generator, as the port's other
  battle rolls do.

Until network protocol 73 (`PastRules::hides_behind_any_planet`) every armed planet was worth
10, the enemy's too, a planet's shadow was 1000 wide, and a cell counted when its
corner was inside the strip's four sides. At Tania the enemy's carriers then came in behind our
planet. Now they stay 27,000 to 45,000 off, as in the original
([plan](../plans/8.1-fleet-lasts.md)).

The strip's rows (`0x54d2d0`) have a fault of their own: when a shadow's lowest corner is off the
map, its edges start there but its rows are counted from the map's first, so the shadow
falls in the wrong place. The port does the same.

## Ways around the planets (pass 215)

`tSCAI_WayPointMovement` (slot 1 `0x54f0f0`) moves a task force to its
goal. In a battle nobody plays (the combat's `+0x2b` unset) it goes
straight there, planets or not, and looks again every 5 seconds. In one
that is played it finds a way (`0x54ee30`):

1. If nothing stands on the straight line (`0x5aea00`, `0x5b1100`), it
   goes straight.
2. Otherwise `0x5afe00` lays cells of 600 over the box around both ends,
   `3400 x n` wider all round (`n` the try, at least 1; `0x5afd80` keeps
   3400 at `+0x3c`), the corner rounded to the cells. Each cell costs 1.
   `0x5b0680` marks every obstacle: a planet is one (`0x5af4d0`) with an
   inner circle of 1000 plus 5 for each point of its size, where cells are
   closed, and an outer one 1000 further, where each cell costs 100 more.
   The two ends are moved to the nearest open cell (`0x5b0dc0`).
3. `0x5adf20` searches from the start: the cell with the least cost so
   far plus guess is taken next; each of the 8 neighbours costs its cell,
   half as much again when the step turns from the one before
   (`0x5ae800`, `0x9160c0`); the guess is the cells left across plus
   those up (`0x5ae840`). After half a second or so of searching
   (`(1 + n) x 500` ms) it stops for the frame and goes on the next;
   a task force of kind 3 or 4 that runs out of time goes straight.
   With no way at all it tries again, wider, up to 4 times.
4. `0x5ae730` keeps every second cell of the way (`0x5ade60`, `+0x3c` =
   2), and `0x5ae890` only those needed to see from one to the next;
   the way ends at the goal.

Other task forces are obstacles too (`0x5b0680`'s second list), unless
they move the same way at the same speed: see "The ways task forces fly".

**In the port** (`battle_map::Map::{way, steer}`, `Map::played`, set when
the battle is filmed; since network protocol 80 only for what a person
orders and orbitals, since 87 not for cover): steps 1 to 4 for planets, with the port's one
planet size (1000), searched to the end in one go (it has no frames to
spread it over), costs in halves so they stay whole. A task force looks
for a new way when its goal has moved more than a cell from the one the
way was found for, and drops it when the line is clear again.

## The ways fighters fly (row 8.1, 2026-12-27)

Read in `tSCAI_FighterIntercept` and out of a running copy at Tania, where each
wing's target, goal and way were kept 12 times a second (`MOO3_RE/arrive81`).

**What a wing is after** (`0x552040`). It looks every 1.5 seconds, up to a third
more or less (`0x551550`; 3 with nobody at the battle). On a side the computer
leads it turns to the nearest enemy *in sight* at every look (`0x551a00`): a task
force, orbital or planet, and a missile or fighter only when it sees none of
those. A person's wing turns only when its target is gone or out of sight. With
nobody in sight it goes to a place at random, up to 22666 each way, and on to
another once within 1700 of it. So at Tania the enemy's wings make for the planet,
which is always in sight, until the player's fleet beside it is seen, and wait
over it if they get there first.

**The place it makes for** (`0x551650`) is 300 ahead of its target the way that
faces, and as much further as a moving target goes until the wing gets there
(worked out three times over, `0x550420`).

A planet and its moons face the way everyone starts out facing (7361 of 8192; one and the same in every
recording), so wings after the planet at Tania make for [179, 241] and wait at [1200, 1200], the open cell nearest
to it. A task force sent at a planet goes by the way it faces as well (`0x54fe50`). Until network protocol 78 the
port's planets faced +y (`PastRules::planets_face_north`), and wings waited on the other side, out of the opening
camera's picture. With the planet gone too they are off to places at random, in both games.
From then on they leave the picture equally fast in both: three seconds after the last loss, when that was the planet, 47
of 100 groups are still in it in the port and 4 of 7 in recordings of the original
([measured](../plans/8.1-fighters-after-a-lost-battle.md)).

**Its way** (`0x54f0f0`) is planned every second, up to a third more or less, as
a task force's is (above), with these differences:

* only planets close cells (`0x5b0680` sets `+0x12` for what neither faces
  anywhere nor moves), and every other cell costs 1, near a planet too;
* the straight line, from the cell nearest the wing to the one nearest its goal,
  is blocked by a planet's *outer* circle and by any task force within 1800
  (`0x5af5b0`), when what is nearest on the line is not one of its ends
  (`0x5aef10`);
* the search runs from the goal back to the wing. Every second cell is kept from
  the wing's end, so the way may end a cell short, and `0x5ae890` starts with the
  *second* of those kept, some 1200 ahead of the wing;
* what blocks the line or a cell is where a task force's *ships* are, taken
  together (`+0x26`, `0x532de0`, copied to the obstacles by `0x5af6a0` every
  frame), not the task force's own place (`+0x18`). The ships fly after it by
  themselves ("Flying to a place"), so on the move they are a second's way
  behind. Of 163 recorded ways a cell long near our fleet at Tania this puts 132
  on the right side, the task force's own place 100;
* when the goal's cell is next to the wing's and the line is blocked, only the
  wing's own cell is kept, and there is no second. `0x5ae890` reads one all the
  same, past the end of its list. So the way is *what the list held there
  before*, then the wing's cell. The list is the wing's own and is never
  cleared: of 104 such ways at Tania 46 started with the second place of that
  wing's way before, 32 with [0, 0], the middle of the map, and 26 with a place
  of another wing's way (a new list lies where an old one was freed). The middle
  of the map is where the planet stands. A wing sent there leaves the fleet it
  is beside, soon has the planet nearest and stays at it;
* a place counts as reached within 224 (100 squared, times 5);
* only every second plan starts the wing on its new way. The others change the
  list and leave it making for where it was.

It slows down only at the end of its way, over the last second (`0x532bc0`).

How much later than straight ahead the enemy's wings came within 3400 of the fleet
at Tania, by the side the enemy started on, is in the table under
[the plan](../plans/8.1-fighters-ways.md).

**In the port** (`battle::wings`, network protocol 72, only in battles somebody
watches or leads; `PastRules::fighters_fly_straight` for older turns): as above,
in steps of a tenth of a second, searched to the end in one go. Of 219 ways read
out of the original it finds 146 to the cell; the rest differ by one cell's start.
Missiles have no place of their own, so a wing after them makes for what they are
sent at. In battles nobody watches fighters still fly straight, as the original's
do, but keep to one target: there the original's computer turns to the nearest
too, every 3 seconds.

Since network protocol 85 (`PastRules::ways_without_leftovers`) the port has the
ships' trail (`Wings::ships`: each tenth of a second a tenth of the distance, with
no turning) and the place left in the list: a wing's own last one, or for its first
way of a cell [0, 0] or, half the time, what any wing planned last. Until then such a
way was the wing's cell twice, and no wing ever left a fleet for the planet
([plan](../plans/8.1-tania-battle-length.md)). A task force's ways go by the
same code, but none of 4181 recorded orders of our fleet was [0, 0], so theirs are as they were.

## How a battle is drawn (pass 203)

The space combat screen (`tGameStateSpaceCombat`) draws the ground first,
then every object, then its interface.

**Camera** (constructor `0x52f270`, limits `0x52f470`, each frame
`0x532700`, matrices `0x5a8fa0`). A scale of 0.12 pixels a unit at the
start, kept between 0.025 and 0.3; turned by 120 degrees; 22.5 degrees
above the ground, kept between 7.2 and 90. It looks at a point 200 up, the
height ships fly at, shown at 400, 300 of the 800 by 600 screen. There is
no perspective: `x = 400 + zoom * across` and
`y = 300 - zoom * (sin(above) * along + cos(above) * (z - 200))`. A
battle opens over the middle of the player's own task forces at 13.5
degrees (`0x4d84a0`, which overwrites the constructor's angle), with
nothing selected. In QA's picture of Pinell at 9:45 the player's two task
forces are at 266, 345 and 509, 262, whose middle is 12 pixels from the
screen's; the port opens the same way, and what differs there is where the
fleets are.

After that the camera stays where it is until the player moves it. No code
frames or zooms it by itself. It follows task forces only when told to:
the list it follows (the handler's `+0x1b8`) is set by `0x5326d0` alone,
from the follow key's switch (`0x4d7f00`, action 0xb: off at the start,
then the selected task forces, and again when the selection changes) and
from the key that goes through the task forces one by one (`0x4d8020`,
action 0xc). Following, it closes twice the distance a second, its step
growing by at most 150 units a second. The number key of a group already
selected brings it over them once (`0x4d8250`), and action 0x22 puts it
above the star, looking down.

**Ground** (`0x5a9880`): dark green lines (5-5-5 colour `0x00a0`) every
3400 units from -68000 to 68000 both ways, and stars in random directions.

**Ships** (`0x5a9ca0`): the `.vsx` model of the owner's race family, an
object for the class: `trn01`, `fit01`, `mis01` to `mis03`, `shp01` to
`shp07`; the New Orions have file 9 and the Guardian file 8. A voxel is
`4 * zoom * size` pixels:

| Object | Size |
|---|---|
| `shp01` to `shp07` | the table at `0x915d90` (8 families by 7) times 0.7 |
| `trn01`, `fit01` | 0.125 for class 1, else 0.25 |
| New Orions' `fit1`, `mis1` | 0.1, 0.35 |
| New Orions' `shp1`, `shp2` | 1.5 and 2 times |

The noses point away from a viewer who has not turned them.

**Formations** (`0x530c60`). Each of a task force's rings (core 0, escorts
1, pickets 2) has a shape and a spacing. A circle (`0x530450`) has the
radius `650 * (ring + 1) + spacing / 2` with the ships evenly around it. A
wedge (`0x530670`) is `L = 2 * spacing + 200 * ring + 200` long; its tip is
`L / 8 + (L / 4 + 50) * ring` ahead, and the two arms go back and out by
`L / ships` at a time, starting half a step back when the number is even.
The game's own test screen (`0x4e7770`) uses wedge, wedge and circle. A real
battle (`0x46c410`, `0x53dd20`) gives all three rings the task force's own
shape (`+0x19`), a circle unless a scenario file says `WEDGE`, with a spacing of
0 (`0x90d520`). `0x530f80` then widens the spacing when two ships would be
nearer than 50, which takes over 80 in a ring. The circle does not turn with
the task force: its last ship is always at -y (read out of the running game).
The one ship of a task force of one is `60 + 100 * ring` from the middle at -y.
QA's picture of an original battle at 10:00 shows it: twelve ships at 650, four at 1300 and one at 1950.

**Closing up.** A ship leaves its ring when its wreck is gone and the last
explosion on it is over (`0x533050`: its `+0x39` is set and nothing of `+0x3c`
is left), 1.75 to 2.5 seconds after the shot that ended it is shown. Then the ring, and only that
ring, is laid out anew for those not lost by then (`0x530e10`, spacing 0): the
same circle with the ships evenly round it. With one ship left in the whole
force, wrecks still there counted, it takes the lone ship's place. Old and new
places are both put in the order they come round the middle of their own box,
from +y by way of -x, and the ships take them in that order (`0x530980`,
`0x539a10`). In a recorded battle at Tania all 13 rings that lost ships did so,
to a unit.

**Flying to a place** (`0x528cb0`). Ships are not fixed to their task force.
Each frame a ship turns toward its place at 3200 of 8192 a second and goes along
its heading by its distance from the place times the frame's time. So one in a
moving force is a second's way behind its place (435 to 516 units at Tania), and
one with a new place eases into it within a few seconds, nose first. The rules
know only the task force's middle: this is all drawing (`tSCD_*`). The port has
it in `moo3_client::ranks`. Played from the recorded middles it is 4 units off the
recorded ships at the median and 31 at most in 99 of 100.

**Planets** (`0x5ab040`): a ball with its surface picture wrapped round it,
turning, `10 * size * zoom` pixels wide, where the size (object `+0x18`, from
the ship record's `+0x10`) is 17 for each point of the body's own
(`0x46b480`). The planet the battle is at and each of its moons is a piece
with a ball of its own and an outline `8 * size + 50` out (`0x537040`): the
planet's holder's colours for its moons too, grey (10 and 3 of 31) round what
nobody holds. All of them start marked `+0x1e` and a working base alone takes
the mark off: a marked one has no health bar (`0x4d94e0`, `0x4d85b0`) and is
nobody's target, but its drawing does not ask for the mark. Their outlines
point back (half a turn from a heading of 0) and go round the ball: the near
part before it, the far part behind (QA's pictures of Pinell IV and its moon). They turn 0.005 of
a circle a second, 0.00025 with no holder. In the port they are `Film::globes`.
The ball is drawn with the camera's own axes (`0x5a8fa0`) but the screen's up
and down reversed (`0x74fb30`, `0x750340`, `0x750120`): the top of the surface
picture is at the bottom of the screen, and the ball is seen from as far below
its middle as the camera is above the ground. The light comes along the field's
x axis whichever way the camera turns, 6 to 32 of 32. In QA's picture of the
original the tan planet at Pinell has its blue cap at the bottom, as this says.
The port does the same (`battle_canvas::planet_at`).
The picture comes from `terrainmaps.txt`
(`0x6b0d50`, `0x6b1040`): `TerrainMaps` gives a kind for the temperature
index (columns) and atmosphere (rows), each the first step that is not
below the planet's value, else the last; `TerrainFiles` has the pictures of
each kind. A destroyed planet has `PIANSSFire3`.

**Health bars** (`0x4d85b0`, layout `healthBarsX`): one a task force,
planet or base, never one a ship. The player's always show, another's only
once it has been seen (`+0x21`, set by detection, `0x53cf90`). With
`f = max(0.08, (zoom - 0.025) / 0.275)` the bar is `270 * f` wide (`280 * f`
for a planet, `100 * f` for a base) and 6 high, centred `(600 + 600 * t) *
zoom` pixels below the place, where `t` runs from 0 at the lowest angle to
1 straight down. **In a network game a player who only watches the battle sees
no bars at all**, of either side: the function returns first when the game is a
network one (`+0x12d0`) and the player's participation is 1, Watch. Alone, a
watcher sees them. A 1 pixel grey frame (132, 132, 132) holds a bar 2 high:
red (20, 0, 0 of 31) under a quarter, yellow (20, 20, 0) under a half, else
green (0, 20, 0).

**Outlines** (`0x537040`). A task force has a five-pointed line on the
ground: point `i` is at angle `i * 72 degrees - heading` and radius 1375,
or 1100 for points 1 and 4 (`0x536bc0`). A planet's or base's is a regular
pentagon (`0x536760`). The line is drawn once in the first colour and again
1 and 2 pixels beside it in the second (of 31):

| Whose | First | Second |
|---|---|---|
| the player's side, allies too | 3, 10, 3 | 2, 6, 2 |
| an enemy's | 10, 3, 3 | 6, 2, 4 |
| neutral | 10, 10, 10 | 3, 3, 3 |
| selected | 20, 20, 10 | 7, 7, 2 |

Under the mouse the first is 10 brighter. Missiles and fighters have none.
The outline goes through everything still in the display's list (`+0x174`), and a
task force leaves that only when its last wreck and the last explosion or shot at
it are gone (`0x533050`); its health bar goes with the last ship (`0x4d85b0` asks
for `+0x1e`). In five recordings of our fleet's end the list lost it 2.1 to 4.1
seconds after the last hit. By eye a fleet is therefore gone some three seconds later than by the
rules. The port took the outline away at once, and now keeps it as long
(`View::burning`).

**Countdown** (`0x4d9d80`, each second in the view's frame `0x4d8290`):
layout `timer`, minutes and seconds left of the game's combat timer, in
grey (15, 15, 15); from ten seconds red and pulsing (text flag `0x1000`, see
"Pulsing words" below), and at 0 red and steady (`0x4d9f00`). No timer, no
countdown. The timer is the game setting `0x97a030`, which a save holds
(600, ten minutes, in QA's turn-200 KLACKON save).

**Damage numbers** (`0x470a30`, `0x5ad140`, `0x5ab930`), with the DAMAGE
TEXT option (`0x97a070`). Each attack on something other than a missile or
fighter gives one number for all of it: `0x46f1f0` has a record for every ready
weapon of every ship of the task force that fires, each at a random ship of the
one it fires at, and the sums run over them all. The missiles of a launch and
the shots of a fighter group are one attack too. It is what the hulls lost in
red if that is above 1, else what the armor lost in yellow, else the shields in
blue. It is rounded, with a minus sign, 10 points, over the place the
target was when hit. It appears 1.25 seconds later and lasts 7, rising 150
pixels over them; past a quarter of that it loses `age / 30` of its opacity
every frame, so it is gone near the middle.

**The end** (`0x4d8af0`). VICTORY, DEFEAT, DRAW or, when time ran out,
`SPBTIMEO`, in layout `results`, growing to 72 points in a quarter of a second.
VICTORY is dark green (0, 15, 0 of 31), DEFEAT dark red (20, 0, 0), both with a
"!" after them; a draw is dark yellow (20, 20, 0). The layout's own colour is
white, which the port showed until 2026-12-27. These words are steady: `0x544d10`
turns the pulse off (text slot `0x8c` with 0). The word comes 5 seconds after
the battle is decided, the health bars go with it (`0x905d90`), and the battle closes 5 seconds
later; see "The ten seconds after" under "When a battle ends".

**Pulsing words.** Text slot `0x8c` (`0x72b960`) sets or clears flag `0x1000`
("Pulsate text") and puts the opacity back to 1. While it is set, `0x72db40`
moves the opacity every 0.05 seconds, by the machine's clock: down by a tenth,
to a quarter once it would go below that, then up by a tenth to 1. That is 0.8
seconds a pulse, never out. The dark red (165, 0, 0) then goes from 165 to 41 and
back; QA's frames of 2026-12-28 have 66, 90, 123 and 140. "GENERAL RETREAT!", the
countdown's last ten seconds and a treasury in debt pulse. The port's battle words went on and off
every half second until 2026-12-28. The port has a pause, which the original has not: a paused battle's
words stay as they are.

**The panel** is `SpaceCombatScreen2`, or only its heading bar
(`SpaceCombatScreen`) as the CONTROL SHELF option (`0x97a069`) or a click
on the bar sets it. TASK FORCES IN BATTLE lists the task forces SELECTED,
up to 12, so it opens empty. Each is a `SpaceCombat_TaskForce_Template`:
its mission's icon (`0x4d6590`) or the planet's picture, and its health.
Clicking one lights it and fills the box beside it (`0x4d6650`), from
`SpaceCombat_TaskForceInfo_Panel` or `SpaceCombat_PlanetInfo_Panel`: the
estimated damage (`+0xc8`), the longest range (`+0xd0`), the slowest ship's
speed (`+0x30`), the most missile volleys any ship has left (`+0xdc`) and
the fighters (`SPBFGT00`, `03` or `01`).

* The list is made again every frame from what is picked (`0x4d6d50`). The box
  is that of the picture clicked last, or of the only one picked
  (`0x4d725a`), so one click on a planet or task force in the field opens it.
  It is emptied when its piece is no longer in the list (`0x4d7370`).
* `+0xdc` is set as the battle starts (`0x520000`, `0x520e80`) and again only
  after a launch (`0x46fe40`). A planet's missile base starts with 100.
* The fighters: None without any (`+0xd9`), In Bay (`+0xd8`) as the battle
  starts, Fueling from a launch on (`0x46fe40`). `0x544290` sets In Bay again
  for every task force and planet still there, at the goal's first look after each 90
  seconds of the battle's clock (`+0x2c`), whoever is out or lost. (Until
  2026-12-28 these notes said "once none is out".) The port does it at 92.5
  seconds, as the wait for the look is rolled in the original.
* A planet's three lines are how many missile, beam and fighter bases it has
  (`MisBase`, `FireBase`, `FightBas`), read from the planet itself.
* The lines' titles are the string table's (`SPBTFMSL`, "Missile Volleys
  Remaining: "), not the words in the layout ("Missile Status: ").
* The name is `+0x84` and the mission `+0x9c`. A task force has its own
  (`0x5256d0`), worded as in CREATE TASK FORCE ("Long Range Attack",
  `TASKLRSS`), or "Unknown mission". An empire's ships that are in none are one force of at most 18
  ships, "System Defense Ships" on "System Defense" ("Guardian" for owner
  `0x20`; `0x46bd90`, `0x525970`). An orbital is a piece of its own, "Orbital"
  on "Defend", no faster than 150 (`0x523300`). These words are in the program,
  not in the string table. A planet's box has no line for a mission.
* The same box serves an enemy that is in sight, with its name and mission. One
  out of sight (`+0x21`) gets no box. There is none for a single ship.
* The damage and range are worked out for every force as the battle starts
  (`0x46c410`), and again about every 20 seconds (`0x552b00`, ordered by
  `0x5529a0`) only for planets, orbitals, forces the computer leads and a
  person's force that was sent to attack (`0x549420`). A person's force that
  holds keeps its opening figures however many ships it loses: read from the
  running game at Tania, our ten system ships say 1267.2 until the last is
  lost.
* The speed and whether there are fighters come from the ships the force
  started with (`0x520000`, `0x51fef0`), and losses do not change them.

### What the port shows

`moo3_sim::film::Film` records a battle that a person's empire is in: every
task force's and planet's place, heading and health five times a second,
and each shot, missile, loss and escape. It changes nothing in the battle
and is not part of the state. `moo3_client::battle_view::View` plays it
from the battle results. The turn is over by then and a beaten planet has lost
its bases, so the film also keeps each planet's bases as the battle began and
the volleys left after each launch.

These are the port's own, not traced:

* planets' sizes: `250 + 50 * size` units across half of one;
* how long fighters take to open out over their target and to close up again
  when they leave it, about a second (shots are drawn from the weapons' own
  rows, see "Weapons' pictures" below, and a shot with none is not seen, as in
  the original);
* every missile is drawn as `mis01`, one for a launch;
* a planet without a picture of its own gets the row of `TerrainFiles` its
  number picks ("When a planet's pictures change" in `ui-layouts.md`);
* every enemy's health bar shows, as the port's battles have no detection;
* a planet's outline is a quarter wider than the port's own planet, and its
  health bar is just under it;
* the camera has no follow keys (plan 9.29), so it never follows;
* a battle can be paused (SPACE), which shows PAUSED at the top, but not in a
  network game. The original has no pause: there SPACE (command 0x2d,
  `0x4d9070`) presses whatever is under the pointer, alone and in a network
  game, until the battle is decided. In a network game the port's does that with
  the command panel;
* a damage number fades by the clock, as it does at 30 frames a second;
* the light on the ships.

### Weapons' pictures (pass 211)

`SCD_Effects.txt` describes how each weapon's shot looks as well as how it
sounds ("Battle sounds" below); its own notes say what each column means.
A row's `AttackTextureFileBase` is the name of a picture under
`Graphics/Space Combat/Weapons/` in `Graphics.mob`, found by its name
whatever its folder (`Comet` is `Projectiles/Comet/Comet_01.png` to
`_10`). With `A_NumFrames` above 1 the pictures are `base_01`, `base_02`
and so on, played at `A_FPS`. The hit's pictures (`HitTextureFileBase`,
`ExploC` for every bolt and `ExploB` for every beam, 15 at 15 a second)
are under `Space Combat/Explosions/`.

**Which shots are shown** (`0x470a30`, `0x53c200`, `0x53cd00`, `0x538ea0`; read
2026-12-27). Not every gun's. The first reading was that each shot is drawn as
it is fired, from its own ship to the ship it hit; that is wrong, and gave a
burst of lines every 2.5 seconds with nothing between.

* An attack counts the hits and misses of one ring of a task force on another,
  by the stack that fired and the stack it hit, what they look like (`Visual`),
  the most a hit could take and the result bits (keys compared at `0x53c1a0`,
  `0x53c1d0`; `0x53c5f0`). A miss is bit 1, but bit 2 at a planet, so it shows
  on the shield. A hit on something already destroyed has no bits.
* A stack is told by its first eight bytes, its owner and its design. So each
  design that fires and each that is hit has volleys of its own, though the
  shots go between any ships of the two rings. A wing of fighters has two for
  each kind in a bay: its first fighter carries the kind's number and the others
  none (`0x5238c0`). (Read in the running game 2026-12-27. Until then the port
  counted by the rings alone, and showed about a third of the shots at Tania.)
* A hit that ends a stack has bit `0x20` too. In a battle every ship and fighter
  is a stack of one, so that is each one destroyed, but never a planet. What
  the same weapon had left to hit it with is not counted.
* Of `N` that are the same, `N / 10 + 1` are shown up to 50, `(N - 50) / 40 + 6`
  up to 200, and `10 + ln(N - 200)` above; all of them with bit `0x20`.
* Those go off one by one over 2 seconds (`0x90d100`), evenly, and all late by a
  random part of the time between two. Guns fire about every 2.5 seconds, so a
  battle has beams and explosions nearly all the time.
* Each goes from a ship of the one ring to a ship of the other, both drawn at
  random as it goes off (`0x5314a0`), sooner one that is not already lost. With
  nobody left in either ring nothing more is shown.
* Lost here means that the shot that ended it has been shown (`0x538ea0` marks one
  at `+0x3a` for each such shot, and `0x539570` starts its end), up to two seconds
  after the battle has it lost. Until then it is drawn, fires and is fired at.
* A shot's own clock starts in the first picture it is drawn in (`0x52aec1`, a bolt
  `0x52a1b1`; flag `+0xc`), so each has one at its brightest however slow the
  computer is.
* A missile (look 1000) has one each, over 1 second.
* A look with no row in `SCD_Effects` is looked up as 999, which has none either:
  nothing is drawn or heard.

**A fighter's shots** look as its row of `fighterweapons` says: the bay keeps
stat 14 (`Visual`) of the table at `0x9bff88` by its weapon's number (`0x520260`,
`0x520e80` for a space base); ships' weapons are in the one at `0x97ed70`. The
thin red and blue beams round a fleet are mostly fighters' lasers and fusion
beams. The port had none for them and drew thick white lines of its own, the
spokes QA saw in the opening exchange.

In the port the film keeps how many shots did the same (`Happening::Shot`'s `by`
and `count`), and `moo3_client::volleys` works out which are shown, with dice of
its own from the moment, so a battle looks the same each time it is watched. A
missile launch is still one missile.

**The shots** (read again for QA 8.1; `zoom` is the camera's pixels a unit,
`+0x14`, 0.12 as a battle starts):

* **A bolt** (`0x52a190`) is drawn at its picture's size times `A_Scale`
  times `zoom`, or times 0.2 when that is more (`0x90c74c`): a 64-pixel
  `Photon` is under 8 pixels across. It flies `A_Speed` units a second from
  where the shooter was toward where the target is, its picture's top
  ahead, and hits when it has flown the distance. One that misses (result
  bit 1) goes on 1500 units past and fades over 500 more.
* **A beam** (`0x52aea0`) is `A_Width` times `zoom` across, or times 0.5
  (`0x90c6d0`), which is more at every zoom the camera has. It narrows and
  dims to 0.6 at the target, and all of it fades over `A_Duration`. The
  picture's height runs along it, repeated `distance / height * A_Comp`
  times (fewer with the camera far: times `(0.5 + zoom)` squared) and sliding
  toward the target at `A_Scroll` hundredths of itself a second. It ends 30
  units short of a target whose shield took some, and runs on 1500 past one
  it misses, dimming to 0.4. It hits at once.

**The hits.** Each result bit adds a picture of its own, so one shot can
show three:

| Bit | Picture | Where |
| --- | --- | --- |
| 2, a shield took some (`0x539150`) | always `ShieldHitC_01` to `_15`, 20 a second (the draw of seven is only for the sound) | on the target, turned so its top faces the shooter (`0x52bad0`) |
| 4, armor blocked | the row's hit picture (`ExploC` for bolts, `ExploB` for beams, 15 a second); a missile's is `ExploC` at 20 (`0x5392d0`) | where the target was when hit (`0x52c0a0`) |
| 8, the hull was hit (`0x539390`) | always `ExploB`, white to orange, 20 a second | the same |

Their size is the picture's (128 pixels) times `zoom` times 0.625 of the
target's class (`0x90c768`), worked out every frame, so `H_Scale` is never
used. The class is the object's first byte (table `0x915d48`): 1 for a
fighter, 5 to 11 for the seven ship models (`0x46c410`). An explosion is at
least its own size, and on the Guardian a shield hit is 15 times and an
explosion 7. Everything here is added to the screen as light, at 0.99, with
no tint and no transparency (`0x778d10` mode `0x34`, beams `0x74`; the
rasteriser `0x755110`, `0x753ac0`: bits `0x10` add, `0x40` repeat).

The port draws them so (`battle_view`'s `bolt`, `beam` and `hit`,
`Canvas::{turned, beam, picture}`). The film has each missile that lands and
its result bits (`Happening::Burst`). Its own choices: a planet's hits are
drawn as the largest ship's (its class is not traced); hits are drawn between
the ships and planets from the farthest to the nearest, a ship after a hit at
its own place, where the original tests the depth of each point (ships stand
before their own explosion in both; for the shots see "What hides a shot"
below); a bolt's flight is measured as it is fired; and the Guardian has no size of
its own. Before this the port drew bolts and hits by layout pixels, whatever
the zoom: bolts five times too large (QA's pale green sparkles were the
`Photon` bolts of the first volley, on the ships that fired them), beams a
quarter as wide, and only the row's picture for any hit.

### What hides a shot (row 8.1)

Everything on the field is drawn into one buffer of a 32-bit word a point:
the colour below, and above it how near the point is, in quarters of a pixel
(`0x74ad60` pictures it). A place's depth is 1000 less how far past the middle
of the picture it is from the viewer, in pixels, kept within 0 and 8000
(`0x5a8ee0`), so the larger is the nearer. Nothing clears it between the
layers (`0x759ed0`). The mode of each thing says what it does with it: 0
draws, 1 draws and writes where it is nearer, 2 draws there and writes
nothing.

| What | Mode | Its depth |
| --- | --- | --- |
| Ships, fighters, missiles, a dying hull (`0x5a9ca0`) | writes | each voxel's own |
| A planet's ball (`0x5ab040`, `0x750340`) | 1 | its middle's and 10 more, the same all over |
| A bolt (`0x52a190`) | 2 | its place's, the same all over |
| A beam (`0x52aea0`) | 2 | from the shooter's middle to the target's; past a target it misses, still the target's |
| A hit or explosion (`0x52bad0`, `0x52c0a0`) | 2 | its place's |
| A missile's trail (`0x529b30`, `0x74da40`) | 1 | see below |

So a shot is hidden point by point by whatever ship, missile or planet is
nearer, its own shooter's hull too: a beam comes out of the hull, not from on
top of it. The shots are in a later layer (8) than the ships (6) and planets
(2), so what hides them is always there first.

**A trail's depth is the wrong way round**: it is asked for without the turn
from "how far" to "how near" (the last argument of `0x5a8ee0` is 0). Past the
middle of the picture it is a small number, behind every ship; on the
viewer's side it is below 0, comes round to the largest, and is before them
all. The port keeps this.

In the port `Canvas` holds the depths (made when the first ship is drawn, so
a large window pays only for the points something stands on), and a model's
picture comes with them (`model::Solid`). `Canvas::{solid, planet}` test and
write, `turned`, `beam` and `line_at` test. Hits still go by the order they
are drawn in, and the pieces of a lost ship and its shock wave are drawn over
the ships.

### How a ship goes (plan 9.15)

`0x539570` starts it when the last shot lands, `0x52cbc0` draws it.

**The hull** lasts 1 + rand(75)/100 seconds; a fighter or missile 0.15.
It keeps on the way it was going at its task force's speed, and turns at a
quarter circle a second about all three axes, in less light (0.35 direct and
0.35 everywhere, against a ship's 0.45 and 0.55).

**Explosions.** From 0.7 of that time one `ExploB` (15 pictures, 20 a
second, `0x539450`) is added each frame, four in all, each staying where it
began. A ship ends with one more. Their size is a hit's: the class times
0.625, at least 1, and 7 for the Guardian.

**The shock wave** (`RWave01`) is only for large hulls, with the effects
option above its lowest: class 8 and 9 one time in five, 10 and 11 one in
two. From 0.75 of the time to the end it grows flat on the ground to
500 units times the class each way, fading from half light. The picture is
a quarter of the ring; its lower right corner is the middle.

**The pieces** (`0x5ad010`, drawn by `0x5abac0`): rand(5) + the class + 2 of
them, `debris0` to `debris3` drawn from the family's own file
(`HumanDebris25.vsx` and so on; the Guardian and the New Orions share
`OrionDebris25.vsx`). Each flies off any way at 850 to 1850 units a second,
spins at 0.05 to 2.05 turns a second about two of its axes, and lasts 3 to
6 seconds, its light going over the last fifth. Its size is a table's by the
class (0.042 for class 5 to 0.333 for class 11) times 4, times 8 for families 1, 2, 3
and 7, and times 15 for the Guardian, which breaks into 101, 201 or 301
pieces by the effects option.

**Warp out** (`warp01` to `warp20`, `0x5ab4c0`) is drawn from a list that no
code found fills, so the original does not show it, and the port has none.
`ExploA`, `ExploD`, `ExploE` and `ExploF` are named nowhere in the program.

**In the port** `moo3_client::wrecks` works each one out from the ship and
the moment it was lost, so a battle looks the same each time it is watched.
The effects option is the options screen's space combat detail
(`spaceCombatGraphicDetail`, `0x97a06c`, 0 to 2). The Guardian and the New
Orions now have their own models (`guard`, `shp0`, `shp1`, `fit1`, `mis1`).
The original's own ship size (`+0x34`) is taken as the 0.3 it is made with
(`0x52ed4d`); whether anything changes it later is not traced.

**Trails** (`tSCD_ShipTrail`, `0x529b30`) belong to missiles only, whatever
the name says (`0x530280`): the first five of a group have one, then every
third to the fifteenth, then every fifth. A missile keeps where it was every
0.1, 0.07 or 0.05 seconds by the effects option, each for 0.5, 0.75 or 1
second, and a line a pixel wide runs back through those points, its grey
going from 20 of 31 to nothing. In the port `View::trail`; it draws one
missile for a launch, so each has one.

**The space combat detail** (`0x97a06c`, 0 to 2) changes the trails, the
shock wave and the Guardian's pieces, as above, and whether planets turn:
only at 2 (`0x528f91`), by 0.005 of a circle a second from 0.005 (`0x46b9fc`),
once in 200 seconds. (The 0.00025 at `0x46bc27` is for the planet shown when
neither side has one there, a battle the port shows without a planet.) It also
picks how finely a planet's ball is cut (`0x9eba09`, 150 less 25 a step,
`0x5ab040`); the port's is worked out for each pixel.

**Behind the battle** there is only black and the grid. The battle's frame
(`0x4d9f00`) draws no stars, and visual QA's picture of the original at
Pinell has none; the port drew 500 of its own until 2026-12-26.

**The list's icons** (`0x4d7014`): a task force has its mission's
(`0x4d6590`), a planet its own small picture, and a station (kind 5) its
owner's race's, `HumOrbitalIcon` and so on by species group (`0x4d65d0`, table
at `0x905ddc`; the New Orions' is `OriOrbitalIcon`).

## Orders in a battle (pass 204)

The battle screen's command panel (layout `SpaceCombatScreen2`, the strip
136 pixels high at the foot of the screen) gives orders to the task force
picked in its list (`TFrcList`) or on the field. Its buttons call
`0x4d73d0` (move), `0x4d7450` (attack), `0x4d77c0` (patrol, `TFCFollR`),
`0x4d74d0` (halt), `0x4d7510` (retreat) and `0x4d7550` (general retreat).
None of them works once the battle is over (combat `+0x1a4`), and in one the
player watches only the general retreat does; see "A battle someone watches".
They go to the battle that is running. A star can have more than one in a turn,
so the port counts an order only in the one it was given in (protocol 109).

| Order | Code | What it does |
| --- | --- | --- |
| Move | `0x534a40` with flag 0, then the click `0x535820` | Clears the task force's own AIs (`0x544c90`) and gives it waypoint movement (`0x545a70`) to the place clicked, firing on the way (`0x54a5d0`, `0x54a7d0`) at missiles and fighters only: the flag for any target (`+0x5c`) is 0 here, and 1 for Patrol and Halt. |
| Patrol | `0x534a40` with flag 1, then `0x535820` | The same with two waypoints, the place clicked and where it is, round and round. |
| Attack | `0x534900`, then `0x534b50` | Targets the enemy clicked. Most task forces attack it as one group (`0x546680`) and besides fire only at missiles and fighters; those of kinds 2 and 3 use indirect fire or their carriers (`0x54bb20`); a planet or base fires at it first. |
| Halt | `0x5360f0` | Clears its AIs; one on the move makes for a point 600 ahead (`0x90c878`) and stops there. It still fires at anything in range. |
| Retreat | `0x5364e0` | Each task force not already going clears its AIs and makes for a point 10000 ahead (`0x90c87c`, GroupRetreat `0x546080`). It is away like any other that retreats. |
| General retreat | `0x4d7550` | Picks every task force of the player's still there and not going, then retreats them all. |

A battle a person controls or watches runs to the whole combat timer, where
one nobody plays stops at half of it (the combat's `+0x2b`, set through
`0x46b250` by the scheduler at `0x467cf9`; see "The real-time battle").

### A side someone controls (QA 8.1)

`0x46b050` looks at how each player of a side takes part (0 control, 1
watch, 2 cede) and sets the side's `+0x39` when none of them controls.
`0x46caa0` hands that to the side's AI, whose first goals (`0x5445d0`)
are one of two lists:

* **Nobody controls it** (`0x5438c0`): the computer leads, watched or not,
  as in "Who attacks whom".
* **Someone controls it** (`0x5434e0`): each task force only gets
  detection and firing at anything in range. It has no movement, so it
  keeps its place and heading until it gets an order, however far off the
  enemy is; it does not turn or chase. Task forces on the indirect fire and
  carrier missions (2 and 3) then launch only at what their guns reach
  (`+0x5a` 0, `0x54aa60`); others with launchers launch at the nearest
  enemy at any distance. Orbitals still circle their planet.

The step that finds new targets and weighs a retreat every 5 seconds
(`0x544340`) does nothing for a controlled side, so it never retreats
unless told to. When an order is done the task force stays where it is
(`0x545f60`); nothing gives it back to the computer.

### Allies on one side (QA 8.1)

The battle screen and the orders know **sides, not empires**. `0x46bf70`
numbers the two sides 1 and 2, `0x46b1d0` finds the side whose list has the
player, and the scene keeps that number (`+0x16c`, set at `0x4d9d30`; 0xff
for someone in neither). A piece has its side at `+9` and its empire at
`+8` (0xaa: nobody's). So, for an ally's ships beside the player's:

* **Colour** (`0x537040`): green like the player's own. There is no third
  colour. An ally's planets and moons too (`0x46b480`).
* **Picking and the pointer** (`0x533380`, `0x52fff0`, `0x52fcc0`): as the
  player's own, together with them.
* **Orders** (`0x5300a0`, which Move, Attack, Patrol, Halt and Retreat ask):
  for every piece picked that is of the side. None asks for the empire.
  General Retreat goes through the side's task forces as well.
* **Camera** (`0x4d9f00`): opens over the middle of the side's task forces.

**Who leads the side.** `0x46b050` takes the last empire in the side's list
that has Control. Only on that player's machine is the side's `+0x2c` set
(`0x46b180`; the host's when nobody has Control), and `0x46caa0` works off
the orders given there only where it is. With a computer for an ally the
player so leads all the ships of the side. With two people of one side on
Control only the last listed leads, and also the other's ships. The first
one's clicks light up and do nothing, even on their own ships (bug 222 in
[original-bugs.md](../original-bugs.md)).

**The port** does it by side too (protocol 114; before, an ally's ships were
red, and nobody could tell a computer ally's what to do though they held
their place). Two differences are on purpose. With two people of a side on
Control both lead all its ships, and the later order counts. And someone who
only watches while an ally has Control calls off their own ships alone with
General Retreat.

### A battle someone watches (QA 8.1)

The command panel is the same as for a player who controls: `0x4d7960` makes
it and hooks up its buttons without asking, and nothing on it is greyed.
How the player takes part is `+0x29 & 3` of the battle's record (0 control, 1
watch, 2 cede):

* Move, Attack, Patrol, Halt and Retreat return at once when it is 1, as when
  the battle is over: no order, no waiting pointer, no word why. Their keys
  (`0x4d9070`) work only when it is 0, and the clicks on the field that give
  orders (`0x534a40`, `0x534b50`, `0x535820`, `0x5360f0`) look too.
* **General Retreat (`0x4d7550`) looks only at whether the battle is over, so
  it works.** It takes each task force (`+0x1a` 1) that is not going
  (`+0x1f`), not gone (`+0x20`) and may leave (`+0x1d` 0, so no system ships),
  picks it (`+0x25 |= 4`), which puts it in the panel's list, and gives those
  of the player a GroupRetreat (`0x5364e0`, `0x5300a0`). They are away fifteen
  seconds later. The computer's look every 5 seconds leaves a task force that
  is going alone and leads whatever is left.
* If there was one, "GENERAL RETREAT!" (`SPBGRETR`) pulses in the place of
  the words at the end (`results`), red (20 of 31) and 50 points (`0x906088`).
  The layout has no word wrap (flag `0x200`), so it stays on one line, wider
  than its rect: only `/p` breaks these words, as in DRAW `/p`TIME OUT. It
  is there with the click; the port plays the turn again behind it, holding the battle.
  The first GroupRetreat to finish takes it away (`0x546290`), or the words at
  the end take its place. That is so in a battle the player controls too.

In the port `Hud::battle_panel` shows the panel, `App::battle_lead` keeps the
five orders to who controls, and `View::call_off` and `View::retreat_words`
are the general retreat. The turn and the host already took a retreat for a
side the computer leads, so neither changed.

### What the port does

The original runs a battle live and takes each order as it is clicked. The
port works a turn's battles out in one go, so an order is a command like
any other (`Command::BattleOrder`, tag 79): the battle's star, the moment
in hundredths of a second, who (`Party`: a task force, a ship on its own or
a planet) and the order. It goes in with the turn's orders, so saves and
replays play it back. The client keeps the state before the last turn and
its orders; when the player gives an order while watching a battle, it
plays that turn again with the order added (`Session::replay_turn`). Up to
that moment the battle comes out the same, so the film goes on from where
it was. In a network game every machine does the same with every
player's orders, as the host passes them on (plan 4.8, "Combat inside a
turn" in [`multiplayer-protocol.md`](../design/multiplayer-protocol.md)).

These are the port's own:

* The scheduler's Control Combat and Watch are commands too
  (`Command::TakePart`, tag 97): COMMIT plays the turn again with it. A
  controlled side holds its place, fires at what is in range and never
  retreats by itself, as above; a watched one is the computer's, with the
  whole timer. A battle without the command (older saves) goes as before:
  the computer leads until an order, and every task force without one.
* In a network battle another person is in, control counts from the host's
  clock, not from the start: they may have watched that far already.
* Orders are checked only in the battle: one for a battle or task force
  that is not there, or for a task force of the other side, does nothing.
* A retreat makes for a point 10000 away from the middle of the enemy,
  not straight ahead, which for a task force facing the enemy would be
  through them (the computer's own retreats do go straight ahead). It is away fifteen seconds later, as for any retreat, and
  then takes no more orders.
* A task force sent after an enemy stops where it is once that enemy is
  lost, and fires at anything in range again.
* A battle someone leads with no combat timer stops after an hour.
* The mouse and the keys are the original's but for what the next section
  names.

### The battle's mouse and keys (8.1, 9.28, 9.29)

A piece is a task force, a lone ship or a planet. Its flags (`+0x25`) say
whether the pointer is on it (1) and whether it is picked (4).

**Pointer** (`0x533380`). It is on a piece less than 750 units away as
seen on the screen.

**Left button.** A drag draws a box (green, or red while an attack waits
for its enemy); it never moves the camera. On letting go:

* A click picks what is under it, a box what is in it: the player's own
  pieces if there are any, else enemies, else the rest. Only one kind is
  picked at a time. With nothing there what was picked stays.
* With Shift a click adds a piece or lets it go, and a box adds.
* A double click (half a second, 250 units), or one with Ctrl, on a piece
  of the player's picks all theirs on the screen with the same mission
  (the name at `+0x9c`, the one the panel shows).

**Right button.** With an order waiting it lets that go. Else the
player's task forces picked attack the enemy under it, or go there.

**Waiting orders** (`+0x1d8`). Move and Patrol take their place as the left
button goes down. Attack takes the enemy under the pointer as it comes up;
on open ground they go there and fire at anything on the way (`0x535120`);
on a piece that is no enemy the order is dropped.

**Keys** (table `0x41b2b5`, done by `0x4d9070`; capitals the same):

| Key | Does |
|---|---|
| M, A, P | Move, Attack, Patrol wait for their place or enemy |
| H, R | Halt, Retreat |
| Tab, F | The camera follows what is picked, or stops |
| 1 to 9, 0 | Picks that group; picked already, brings the camera over it at 13.5 degrees (`0x4d84a0`). With Ctrl: makes the group |
| G, V, X, T | The grid, the ships, the health bars and the outlines on or off. With the outlines off the one under the pointer still shows. The bars go at the end of the battle |
| Enter | Above the star, straight down, unturned |
| Escape | Drops the order that waits; after the end, leaves |
| E | Starts an order (`0x534940`) that nothing finishes |
| S, C, D, Z, J | In the table, but do nothing |

**Held keys** (`0x4d8db0`), by the key as for the map: the arrows move the
camera `1200 * 0.95 / zoom` units a second, `[` and `]` (Insert, Page Up)
turn it and `;` and `'` (Home, End) tilt it half a circle a second, `=` and
`-` zoom by six times the zoom a second. Each gathers its speed, and loses
it, in a quarter of a second. The window's edges move it as the arrows do.
A notch of the wheel (`0x531670`) holds the zoom key for
`MouseWheelSensitivity * 1.5` frames. Whether a key is down is asked once for
each frame drawn (`0x6e4ba0`, `GetKeyState`), and counts for that frame's whole
time: a tap goes further where frames are slow (QA under Wine, 2026-12-27:
twelve taps went as far as half a second's hold).

**Cursors**: friend over the player's own, enemy over an enemy; attack
while an attack waits, attack (moving) over an enemy then and invalid over
their own; move and patrol while those wait; the arrows at the edges.

**In the port** (`battle_controls.rs`):

* The nearest piece in reach is the one under the pointer; the original
  marks every one in reach.
* A planet can be pointed at anywhere on its disc.
* Kept from before, where the original has nothing: the middle button
  drags the ground, a drag with the right button turns the camera, Space
  stops the battle and Escape leaves it before its end too.
* The wheel's frames are fortieths of a second, and the zoom moves by whole ones
  however fast or seldom the battle is drawn. A notch sets the frames left
  (`0x531670`), it does not add to them: six at the usual sensitivity, however
  long they last. So in the original a notch goes farther the slower the
  battle is drawn: to 0.87 at 80 frames a second (measured in a copy's memory,
  `+0x70` of the scene), and to about 0.65 for QA under Wine. A copy on Windows
  draws the empty opening at Tania 80 to 95 times a second and the fight 33 to
  60. PR 694 took sixtieths, which gave 0.78; a fortieth
  (`hotkeys::DRAWN_FRAME`, for the galaxy map too) gives 0.6 out and 1.7 in,
  near what QA sees.
* A key let go before the camera's next step still counts for that one, on the
  galaxy map too (`HeldKeys`): the port moves the camera 25 times a second, and
  short taps were lost.

## Battle missions (pass 209)

Before a space battle each side has a **mission**, the combat action the
combat scheduler shows (`SCHACT00` to `SCHACT04`):

| Code | Mission |
|---|---|
| 0 | Assault Planet |
| 1 | Intercept Fleet |
| 2 | Blockade Planet |
| 3 | Defend Planet |
| 4 | Hold Position |

The combat record (`0x188` bytes, made by find battles `0x4d0a50`) holds
two side records, side 0 at `+0x38` and side 1 at `+0x88`. Each has the
mission (`+0`, a `u32`), the five missions it may take (`+4` to `+8`, one
byte each, by code), its empires (`+0xc`), its task forces (`+0x3c`) and
the planet it aims at (`+0x4c`, a packed planet id, `0x692170`). The
battle's own planet is at `+0x20`; `+0x182` marks a battle called off and
`+0x183` one won without a fight, with the winner (1 or 2) at `+0x30`.

**Which missions a side may take** (find battles, as it makes the
record). For each side: whether an empire of the side has planets in the
system that count (colony slot 300, `+0x12c`, above 0), and whether it
has ships there to fight with (a task force in the battle, or a ship of
its colony at the star). Then:

* Intercept Fleet for both when both have ships.
* A side with planets may Defend Planet, and the other side may then
  Assault Planet if it has ships.
* A side without planets may Blockade Planet when the other has planets,
  else Hold Position.

**The computer's choice** (`0x634c50`, for both sides, a person's
included). It gives a code and a planet. It has a random stream of its
own (`0x6f64b0`), seeded with the turn counter (`+0xa` of `0x9d8d94`, one
more than the turn just played), the star (0 counts as 255) and the byte sum
of both sides' empire slots; both sides' calls start it the same. Its figures:

* `M`, the side's strength (`0x632550` plus `0x6326e0`): the hull points
  (design `+0x80`) of the warships (design `+0x48` below 7) in its task
  forces in the battle (`0x49b8c0`, the three rings) and of its ships at
  the star outside task forces (the colony's slot `0x14c` list, its system
  ships; an orbital is in its planet's own list, `+0x194`, and is not among them).
* `E`, the enemy's: the same for every ship, warship or not (`0x49b9c0`).
* Both are meant to scale an empire's ships by the technology factor
  (`0x631f30`, as in "Strength" in `ai.md`) of each enemy empire, but
  each empire is asked about itself (`0x62d040(o)` then `0x631f30(o)`),
  so the factor is 1 (original bug 77). The factors are added over the enemy's empires
  and divided by their number. Asked about the ships' owner it is the owner's
  technology level over the enemy's, halved above 1. A game of 1.3 does that
  ([plan](../plans/weigh-battles-1.3.md)).
* `P`, the side's planets in the system that count, and `Q` the enemy's.

A code becomes a mission by a preference order (`0x634b40`): code 0 takes
the first open of Assault, Intercept, Blockade, Defend and Hold; code 1
of Intercept, Blockade, Defend, Hold and Assault; code 2 of Blockade,
Defend, Hold, Intercept and Assault. With none open it is 5.

1. A side with empire 32 (the Antarans' and the Guardian's) prefers code
   1.
2. A side with the New Orions (empire 0) follows its strike force: see
   below.
3. When the enemy has no planets here and the New Orions are among them,
   code 2.
4. When the enemy has planets here, the side's task forces are walked
   until one has a duty (order 73, `+0x20`) other than 0; one with duty
   0 (explore) aimed at this star has its duty cleared (`0x49bf50`).
5. `M` at most 0: code 2.
6. `B`, the highest border policy (`0x5be080`) of an empire of the side
   towards one of the enemy's, leaving out 4 (no record); 4 when all
   are. `B` 0 (a quiet front): code 2.
7. The advantage needed, `A`: `MilitaryAI.txt` `AdvantageNeeded` row `B`,
   column 1 when `P` is above 0, else column 0 (`0x6868b0`; the loader
   `0x686be0` puts 1.5 and 0.9 in a missing cell). The install has 1.5
   in column 0 and 0.9 in column 1, but 0.9 and 0.4 in row 3.
8. The target (`0x636880`), drawn from the side's stream. For each enemy
   planet here (by empire, then the colony's planets in order), `v` is
   its value times its regions (slot `0x464`, `0x6a6ce0`: `+0x168` times
   `+0xfc`), at least 100. The value is the one its last planet turn left,
   which the saves hold. Its defence `D` is its defences (slots
   `0xec(0xff)`, `0xe0` and `0xf4`, as the New Orions' strike reads them)
   times the average technology factor of its owner against the side's
   empires (here the factor is real), plus `E`. `r` is `M / D`, or 2 when
   `D` is not above 0. When `r - A` is above 0 the planet goes in a first
   squared list (`0x4201c0` mode 2, floor 0.2 of the average) with weight
   `ceil(v x (r - A))`; else in a second with `ceil(v x r)`, at least 1.
   A draw from the first, when it has any, gives the planet and "found";
   else a draw from the second gives the planet only.
9. `B` 1 (a defensive front) and no planets of its own: when one of the
   side's task forces has duty 5 (attack) at this star against an enemy
   empire (`+0x24`, `+0x27`), code 0 if found, else 1; with none, code 2.
10. `B` 3: code 0 when `P` is 0 or the target was found, else code 2.
    The game never sets policy 3 (`DefaultBorderPolicy` has 0 to 2).
11. `B` 4: `d`, the average `RceDiplo` modifier of the side's empires,
    rounded, and a list of two, of the squared kind too (floor 0.2): 1
    with weight `d + 1`, 0 with `4 - d`. Drawing 1 gives code 2. KLACKON's
    `d` is 1, so the weights are 4 and 9 and it holds back 4 times in 13.
    (Read as a plain list until protocol 106, 2 times in 5. Recorded in the
    running original on `kl206.gam`, 2026-12-29: every roll is the port's.)
12. Found: code 0.
13. Otherwise code 1 when `M` is above `A x E`, else code 2.

The planet returned is the target's (step 8) in every case after it.

**The New Orions' choice.** Their first task force at the star that is
not finished (`+0x75`), not moving (`0x49a520`) and has duty 5 at a planet
that exists gives an aim: its planet (`+0x24` to `+0x26`) and empire
(`+0x27`). The advantage they need is 0.9 throughout.

* No aim: code 2 when they have no planets here. Else, when the enemy
  has planets here, code 0 at the target if there is one; else code 1.
* The aim is at another star: code 1 when they have planets here. Else
  code 0 at the target when there is one and its owner is the aim's
  empire, or it was found and they are at war with its owner (relation
  state 3, `0x5bdfb0`). Else code 1 when they are at war with an empire
  of the enemy, else code 2.
* The aim's planet is here but no longer the aim's empire's: code 0 at
  the target when it was found and its owner is the aim's empire or at
  war with them; else as above, code 1 or 2.
* The aim's planet is here and still theirs: code 0 at that planet when
  the aim's empire is in the battle; else code 0 at the target if there
  is one, else code 1.

**The mission given** (find battles, after the choice). When the
computer's mission is not open: Intercept when Assault is not open
either, or when Intercept is; that is, a side may be given Intercept when
it is not open (original bug 76). Otherwise the first open of Blockade,
Defend and Hold, or Assault when none is. An open Assault with no planet
falls back the same way. An Assault with a planet keeps it as the side's
target (`0x479a80`).

**Pairing the missions** (`tCombatSchedulerActions` kind 1, slot 11,
`0x467680`). Only a person's commit posts it (`0x467680` kind 0, once
every person in the battle has committed), so only a battle with a
person in it is paired. The player's empire under auto-run counts: the
game cedes its battles as the space phase opens (`0x4da610`, by the same
`0x475350` as the scheduler's button), which posts the mode and then the
commit, though nobody sees the scheduler. Over 13 auto-run games of the
original 203 of its battles were called off; the port pairs them too since
protocol 121 (`GameState::pairs_missions`). First a side that assaults with no target takes
the first planet of the system, in order, that belongs to the other
side and counts (planet slot `0x42c`). Then:

| Side 0 | Side 1 | The battle |
|---|---|---|
| Assault | Assault | A roll of `[0, 100)` from a stream seeded with the star: below 50 side 0 defends at side 1's target, else side 1 at side 0's |
| Assault | Intercept or Defend | At side 0's target |
| Intercept or Defend | Assault | At side 1's target |
| Intercept | Intercept, Blockade or Hold | Away from the planets (`+0x20` cleared) |
| Blockade or Hold | Intercept | Away from the planets |
| Intercept, Blockade or Defend | Defend | Called off |
| Defend | Intercept or Blockade | Called off |
| Hold | Hold | Called off |
| Anything else | | As it was |

When the battle then has a planet with no working defence base
(`PlnShd01`, `MisBase1`, `BeamBase`, `SpaceBas`; planet `+0x398`, method
`+0x14`) and nothing in its list at slot `0x27c`, and the planet's side
has no task force in the battle and no ship of its colonies at the star,
the other side wins at once. A battle called off or won at once is not
fought.

**Setting the battle up** (`0x46b480`, every battle). When both sides
assault, a roll of `[0, 100)` seeded with the star, below 50, makes side
1 defend; else side 0. Then the battle's planet is the target of the
side that assaults, side 0 first; with no side assaulting it has none.
Only with a planet are the system's planets placed and given combat
objects, and every side owning one of them is marked as defending
(mission 3). The sides start as "Where the sides start" says, a side
marked 3 holding the planets.

**In the port** (`moo3_sim::battle_missions`, `battle::plan`): all of the
above, the choices before all battles in `fight_battles` and the pairing before each. What is simpler or a guess:

* the strengths leave out the technology factor, which is 1 (bug 77);
* the target's planets are the ones of the enemy's empires in the
  system in the order they came to have them, their value the one their last turn left
  (`Standing::worth`), and the squares of their weights run over 32 bits as the original's do (bug 221);
  all three since protocol 101, with orbitals counted only for their own planet;
* the port's task forces have no exploring duty, so step 4 clears none;
* finished task forces (`+0x75`) need no check: the flag marks one with no
  ships left (`0x49a340`, `0x49a400`, `0x49bb90`), which brings none;
* the New Orions' duty names a star and an empire, not a planet, so their
  aim's planet is the first of that empire's at the star;
* the dice are the original's (`Dice::of_battle`, since protocol 50), so a
  save of the original's gives the same planet: KLACKON's landing of turn 202
  goes to Pinell IV in both. A game begun in the port uses its own empire
  numbers as slots. Each roll of 100 has a stream of the port's for the star;
* the won-at-once check counts the planet's side's ships in the battle,
  and the planet's list at slot `0x27c` is not read.

## The combat scheduler (pass 210)

Before the space battles are shown, the original puts up the combat
scheduler (`0x47f840` for the space phase, `0x484dd0` bombardment, `0x486a30`
ground; layout `schedule` in `CombatSchedulerScreen.dat`). It lists
each battle the player is in as a `comEntry` row:

* SYSTEM, the star;
* PARTICIPATION MODE, a radio group (`ParModeR`): Cede Control, Watch or
  Control Combat;
* COMBAT ACTION, a radio group (`CmbtActR`) of three buttons that the
  screen fills with the missions open to the player's side (`SCHACT00` to
  `SCHACT04`);
* FRIENDLY and HOSTILE PLAYERS, each side's empires and strength;
* STATUS, with a COMMIT button.

CEDE CONTROL AND COMMIT ALL REMAINING BATTLES (`0x475350`) cedes every
battle not yet decided, and NEXT PHASE (`0x484c60`) asks the same
(`CEDEALL`, answered by `0x484d80`) while any row's state (`+0x28`) is
below 7; else it shows `SCHWAIT0`. A choice goes out as a
`tCombatSchedulerActions` message: kind 2 the mode, kind 3 the mission,
kind 4 the planet target; once every side has committed, kind 1 pairs
the missions ("Battle missions" above).

The port plays the turn before the screen shows, so a new mission is the
order `Command::BattleMission { star, against, mission }`, kept in
`BattleOrders::missions` and played again with the turn as a battle
order is: where the mission is open to the player's side it takes the
computer's place (`battle::plan`), and the screen then shows what came of
the battle. `TurnReport::schedule` lists each battle with a person in it
(`battle_missions::Scheduled`: the sides, their ships, open and computer
missions, the missions gone in with, and whether it was fought, called
off or won without a fight). The client's `moo3_client::scheduler` draws
the rows over the window, from the layouts.

The rows start on Cede Control, as the original's (`0x4746c0`).

**A fleet that stays without a fight** (2026-12-30,
[figures](../plans/idle-fleets-at-home.md)). An attacking task force keeps its
duty while its star has something to attack. When its side is too weak to
assault, it blockades or intercepts, the planet's side defends, and the table
calls the battle off, turn after turn. The original's attackers stay from one
turn to the next as often as the port's (1,634 and 1,644 of 1,741), some for 40
to 60 turns, with a war or without. An attack declares no war: in 22 new games of
the original without orders 19 of 20 Neutral attackers of the player's home
were still Neutral at turn 80, bombardment and all.

**The screen traced again (plan 8.1, 2026-12-22).**

* The header, `CSBTLEFT` "COMBATS LEFT TO CONTROL OR WATCH:", is not a
  count of battles. It is the game's "combats per turn" setting
  (`0x97a038`, copied to `0x9d91e8`), shown while above 0. COMMIT lowers it
  by one for a battle to watch or control. At 0 the screen presses CEDE ALL
  itself (`0x47fb69`). With no limit (-1) it shows nothing.
* TIME REMAINING and the time show only with a time limit (`0x97a034`). The
  time turns red (`0x769680(0)`) at 10 seconds.
* A row draws by its battle's state (`0x47fe60`). Not committed
  (`0x47ff30`): the star's picture in `PlntBmpR` (`0x491780`: `B`
  `BlueWhiteSun`, `K` `OrangeSun`, `O` `PurpleWhiteSun`, `M` `RedSun`, `A`
  `WhiteSun`, `G` `YellowSun`, `F` `YellowWhiteSun`, all with `_sm`); the
  player's own name on the friends' first line with `ico_BSCede`, `ico_BSWatch`
  or `ico_BSFight` for the way they take part; the allies and enemies below
  from the templates `allyEnt` and `enemyEnt`, computer players in green
  (`0x769330(0, 15, 0)`); each side's strength; COMMIT, and no other status.
* A finished row (`0x482a80`) is `resEntry` ("Combat results" in
  [ui-layouts.md](ui-layouts.md)).
* COMMIT (`0x483a40`) picks the row. The first battle committed to watch or
  control cedes and commits every open one above it; `0x9eb9a0` counts those
  and stops it happening again, so from the top row it has not happened yet.
* Any press on a row picks it (`0x484940`); `outline`
  (`pic_selcombatentry_2pb`) is drawn round it, the top row's at first.
* SYSTEM VIEW starts grey and is lit when a row on Assault Planet is
  pressed; the top row being picked from the start does not light it (QA saw
  this at Pinell, 2026-12-26; `Phase::pressed`). It shows the system to choose the planet in (below).
* The strength shown (`0x471710`, `Scheduled::strength`) is each side's
  ships in the battle: the live ships of its task forces, less any that
  got away, and its system ships there. When a side's mission is Assault
  Planet, the owner of the planet it attacks gets 1 for the planet and 1
  for each of the planet's orbital ships, and no other orbital ships count.
  The port does not know which planet an orbital ship is at, so it counts
  all the owner has at the star. On QA's turn-200 KLACKON save, Pinell is 11 against 19 in both.
  A finished row counts again by the same rule, so a ship that got away is
  not among those left: QA's notes have DEFEAT, 0/11 and 19/19 there, and
  the port loses 10 with 1 away and the enemy loses none, played,
  watched or ceded. "0/1" does not mean the ship was destroyed. The save's own timer (ten minutes) does not change
  that: the battle is over after 59 seconds.
* **"6 / 5"** (2027-01-01, [plan](../plans/battle-texts.md); read in the program, not watched). The two numbers of a
  finished row are counted at two times, each by the missions of that moment. `0x471710` adds the planet when side 0's
  mission (`+0x38`) is Assault Planet, at its target (`+0x84`), else when side 1's is (`+0x88`, `+0xd4`). It has three
  callers:
  * `0x475083`, as the battles are found: the first number brought (`+0x130`), by the computer's missions;
  * `0x469ec3`, when the battle is over: what is left (`+0x158`), by the missions it was fought with;
  * `0x47f2ad`, as RETURN TO COMBAT SCHEDULER leaves SYSTEM VIEW (`0x47f0e0`): the brought number of the row picked, again.

  Picking a mission (`0x474d00`) or a planet (`0x474dd0`) counts nothing. So when a person changes to Assault Planet and
  the computer had meant something else, the planet is only among those left, and a defender who loses nothing reads "6 / 5".
  Who picked the planet in SYSTEM VIEW and came back from it reads "6 / 6", on that computer alone; with no planet picked
  there is none to count (`0x6921c0`). The port has done that last part too since
  2027-01-01 (`Scheduled::recount`, `Row::count_again`). In a game of version 1.3 `recount` goes by the planet the battle is at,
  as the last number does, and every row shows it from the start (`scheduler::rows_of`), so "6 / 5" is never seen.
* The count is taken after the turn's building. On QA's KLACKON turn-202
  save Tania shows 11 against 180: nine system ships in the save, a tenth
  (`SysDesPtD438`) that Tania finishes as the turn is played, and 1 for the
  planet assaulted. Read from the running original's memory on 2026-12-27:
  the tenth ship is not there after loading and is there when the scheduler
  opens. The port showed 10 until network protocol 68, as its planets built
  after the battles (see [`economy-turn.md`](economy-turn.md), "When").

The port plays the turn first, so a row keeps what came of its battle to
itself until it is committed (`Row::done`). Ceded, it is finished at once.
To watch or control, the battle view opens, and when it closes the scheduler
comes back with the row finished. `scheduler::Phase` holds the rest: the
combats left, the row picked, the question. NEXT PHASE with open battles
asks `CEDEALL` in the original's yes or no box (`question.rs`, `0x7294d0`:
`pic_errorwindow` 400 by 200 in the middle, the words at 166, 14, YES at 184
and NO at 284, 153). The setting is `Settings::combats` (save version 9,
protocol 11), read from the original's save header. Finished rows give the
strength brought, less the ships lost, against the strength brought. The original's own count of what is
left (battle `+0x158`, `+0x168`, `+0x178`) was not followed to its source, so
ships that retreated may count otherwise there.

Not ported: the timer's flashing. (The bombardment and ground versions came
with 9.16.)

**SYSTEM VIEW (2026-12-26, `0x47f0d0` to `0x47f5c8`).** Read from the program,
not watched in the original.

* Opening it hides the list (`CbatsLst`) and draws the battle's system in the
  list's box (`CmbtsBkg`, 774 by 428) with the star system screen's own view
  (`0x4919f0`), so the planets lie on that box's diagonal. The planet the side
  goes for has the turning ring (`0x9d9104`). CEDE ALL and NEXT PHASE go grey,
  and the button reads `SCHSCLDR`, RETURN TO COMBAT SCHEDULER; pressed again
  (`0x47f0e0`) it brings the list back.
* While it is up (`0x9eb9d5`), the pointer over a planet of the other side is
  the enemy cursor, over any other the invalid one. A click on the other
  side's planet (`0x48fb00`, event 5) sends `tCombatSchedulerActions` kind 4
  with the planet; the view stays up.
* The view is marked (`+0x114`, set at `0x47f43d`), which leaves the orbits'
  lines out (`0x492190`); QA's picture has none either.
* That click also puts up PLANET FORCES, the planet's name and its ground
  units, bases and orbitals (`SystemForces_PlanetInfo_Panel`, `0x48f800`), and
  makes the ring; both come from the same call. The box is a child of
  `CmbtsBkg` and keeps its place from the bottom of a system 535 high, so it is
  at 20, 323, as in QA's picture. The port shows ring and box together for the
  planet the side goes for, from the view's opening on, and so does the
  original: QA saw it open on Pinell V, all five counts 0, on the turn-200
  KLACKON save, and the port opens on the same planet with the same counts.
* The port's order is `Command::BattleTarget { star, against, orbit }` (tag 140,
  protocol 55), kept in `BattleOrders::aims`. It counts while the side's
  mission is Assault Planet and the planet is the other side's; with none the
  computer's choice stands, or the first planet as the missions are paired.
  `Scheduled::targets` holds what each side went in with.
* The port plays the whole turn first and again after each choice, so its game
  already has the battles' outcome while the scheduler is up. The view and its
  clicks go by the game before the turn (`scheduler::before_battles`); until
  2026-12-26 a planet the assault would take showed in its new owner's colour.

**No bombarding or invading from the battle screen.** The space combat screen
has no such button. BOMBARD PLANET, UNLOAD ALL ORDNANCE and LAND TROOPS are in
one layout only, `GroundCombat_Phase1_Panel` (`BombdPl`, used at `0x44386e`),
which is ORBITAL ATTACK, opened from the bombardment phase after the battle;
the port has it (9.16). Of the `SystemOperational_*` layouts the program names
only `SystemOperational_PlanetInformation_Panel` (`0x495028`).

### The scheduler in a network game (2026-12-25)

Read from the program, not watched in a live game of two people.

* **When a battle starts.** Every choice is a `tCombatSchedulerActions`, done
  at home and sent to every seat (`0x467680`). On a commit (kind 0) the host
  counts the empires that have committed (`0x46b250`), computer players from
  the start (`0x4d0a50`); when all have, it sends kind 1 to those who watch or
  control, which starts the battle. There is no other start and no time limit:
  the scheduler waits as long as its people take.
* **Every battle is asked about.** Missions are paired, which can call a
  battle off, only after the commits (kind 1), and the phase goes on only when
  every battle in the list has come to state 7 (`0x4b63c0`). So the scheduler
  also comes up when the computer's missions would mean no fight, such as
  Blockade Planet against Defend Planet, and does so each turn the two meet. The
  port left such a turn out in a network game until 2026-12-25
  ([plan](../plans/called-off-battles-network.md)).
* **The time limit** is SCHEDULER TIME LENGTH (`0x97a034`), none by default
  and apart from the space combat timer (`0x97a030`). The host's goes to
  everyone in a new game (`0x4eadb0`, `0x4aa9a0`). A resumed one goes by the
  save's, on every machine (`0x4b19fc`, after which nothing sends the host's);
  the save has the one its machine had when saving (`0x4b166e`). CONFIRM in the options puts a player's own in its place on
  their machine (`0x455b70`). Each machine counts down for itself
  (`0x4b63c0`), from the full time in each phase and on coming back from a
  battle, and a second after 0:00 presses CEDE ALL.
* **What the other sees.** Modes (kind 2) and missions (kind 3) are kept but
  not drawn. A commit turns the player's own name green (`0x4836c0`,
  `0x769330(0, 15, 0)`); once every friendly empire has committed their row
  goes to `SCHINPRG` "IN PROGRESS" over the tile `c4iii_1pb` at half strength,
  with the radio groups disabled and COMMIT hidden (`0x481750`, `0x484b50`).
  (The code would turn an ally's name green too, but looks for a node the row
  does not have. A list built anew by `0x481750` has every name green; the
  port keeps the colours the row had.)
* **Who sees the battle:** those on Watch or Control. One who ceded stays on
  the scheduler. Both sides' missions count, one a side: the last message of
  two allies wins.
* **CEDE ALL** (`0x475350`) asks only for state 0, which a battle has until it
  starts: a player waiting for the other one's commit goes from Control to
  Cede with it. The port does the same.
* **A player in no battle** gets the "Resolving Remaining Space Combats" panel
  at once, with no list, and the phases' other words after it. Everyone moves
  to the next phase when every battle of the turn is over (`0x4b63c0`).
  `SCHWAITG` "WAITING FOR ALLIES" is never named by the program.
* A player who drops out cedes what is open (`0x4b6c80`).

The port: `moo3_net::battles` (the host's `Table`),
[multiplayer-protocol.md](../design/multiplayer-protocol.md) and the client's
`poll_fight`. Not ported: the scheduler coming back over the panel to redraw a
battle resolved after CEDE ALL.

### "WAITING ON OTHER COMBATS" (2026-12-29)

* **Which battles wait.** Once a turn's battles are found and those that are one
  put together, `0x474fe0` groups them by the task forces they share, and
  `0x472820` has each battle hang on every earlier one of its group that has a
  task force of its own in it, on either side. Planets and system ships make no
  battle wait: they are not in those lists yet.
* **How long.** Until all of those are over (state 7, `0x4748d0`). As a battle
  ends (`0x468970`) the rows of those it held up are drawn anew.
* **What the row shows** (`0x47ff30`, `0x481750`): `SCHDEPEN` over the tile
  `c4white_semi` at half strength, both strengths as "???", both radio groups
  disabled and no COMMIT. It goes before IN PROGRESS.
* **Whom it shows to:** everyone in the waiting battle, in a game alone too, and
  also when the battle waited for is one they are not in.
* **CEDE ALL commits a waiting battle too** (`0x475350`), and its start does not
  ask what it waits for.
* The computers' own battles start as soon as they are free (`0x4b63c0`), so a
  person never waits for one that waits for nothing itself.

The port: `Scheduled::waits` (worked out in `moo3_sim::battle::waits`) and the
client's `scheduler::waits`. In a network game the host's word that a battle is
over reaches every machine (`BattleNews::Settled`). Not ported: within a group
the original puts the battles in an order drawn from a table by the battle's
number; here they stay in the order of the empires.

### A star's later battles (2026-12-29)

All of a turn's battles are planned before the first is fought. The find-battles step (`0x4d0a50`) fills each side's task
forces, the open missions and the computer's choices, and ends with `0x474fe0`, which counts every battle's strengths
(`0x471710` with 1, kept at combat `+0x130`). Only RETURN TO COMBAT SCHEDULER counts them again ("6 / 5" below). So:

* **The strength shown** for a star's second battle has the ships the first one cost, lost or away (bug 220). While
  it waits the row says "???"; after that it shows the old count.
* **When a battle is over** (`0x468970`) `0x471710` runs once more, with 0, into `+0x158`: ships that are alive, in task
  forces not marked as got away (`+0x2c`), and the system ships. A finished row shows that over the first count.
* **Who fights.** Setting a battle up (`0x46bf70`) makes an object for each task force of its list by `0x5256d0`, which
  passes over one marked as got away. System ships are gathered anew (`0x46bd90`).
* **Won at once** (`0x467680`) asks for the number of task forces in the planet's side's list (`+0x74`, `+0xc4`), which an
  earlier battle does not change.
* A side with nothing left loses at the first look; with both sides empty the one that looks first wins (`0x544d10`
  asks for the enemy before itself).

The port: `battle::found` (before all battles), `battle::still_at` (as one starts and ends), `Scheduled::left`. Until
protocol 98 it did all of it battle by battle, and ships that had got away fought again
(`PastRules::later_battles_anew`).

Version 1.3 (plan row 10.9) keeps the missions chosen before the first battle, but counts a later battle's strengths as it
starts, lets no side without a ship win a planet at once, and has no winner when both sides are gone.

## Battle sounds (pass 206)

Every ship weapon's `Visual` number in `WeaponsTable` is the `ID` of a row in
`SCD_Effects.txt`, which has two tables: `SCD_BoltWeaponEffects` for shots
that fly and `SCD_BeamWeaponEffects` for beams. `0x537630` reads both. A
row gives the shot's pictures and its speed (bolts) or how long it lasts
(beams), plus two sounds: `A_SoundFile` as it fires and `H_SoundFile` as it
hits. All 24 ship weapons have a row, and every sound the rows name is in
`Sound.mob` under `Sound/SpaceCombat/` (one has a space in its name,
`hbe_ ArgonRip`, and so does the file).

The shot effects (`tSCD_EnergyBoltWeaponEffect_v2` `0x52a190`,
`tSCD_EnergyBeamWeaponEffect_v2` `0x52aea0`) play the sounds at the place
in the battle where they happen:

| When | Sound |
| --- | --- |
| The shot is fired | the row's `A_SoundFile` |
| It lands with result bit 4 (armor blocked) | the row's `H_SoundFile`, with the hit's explosion |
| Otherwise with bit 2 (a shield took some) | `ShieldHitA` to `ShieldHitG`, drawn 0 to 7 (7 is `A` again) |
| Bit 8 (the hull was hit) | `HullHit` |
| The target is destroyed | `StackExplode` |

The missile effect (`tSCD_MissleAttacksEffect_v2` `0x52c5d0`) uses
`StackExplode`, `HullHit`, `ArmorHit` and the shield sounds the same way.
When the battle ends, `0x4d8af0` plays `win`, `loss` or `draw` (also for a
battle that ran out of time) with the result's text. A battle on screen
plays the race's Conflict theme (see `music.md`). The volume is the
options' space combat effects (`SpaceCombatSoundEffectsVolume`).

The port's film keeps each shot's `Visual` and its result bits
(`Happening::Shot { visual, struck, .. }`, `film::struck`). The battle view
(`View::sounds`) plays those that are shown ("Which shots are shown" above) as
time passes. A bolt lands when it has flown
the distance at its row's `A_Speed`; a beam lands at once. A missile that
lands sounds for each part it hit. A lost ship sounds `StackExplode`
whatever destroyed it. The shield sound is picked from
the shot's time and the shooter, not drawn. A jump in the battle's time
sounds only its last half second.

**How loud, and how many** (`0x538530`, `0x5389b0`, plan 9.15). A sound's
volume is 1 less its distance on the screen from the middle, over 500 pixels
at most, times the camera's `zoom` or 0.6 if that is more (it always is), and
never under 0.3; then the options' volume. It fades to nothing over a second,
a beam's over its `A_Duration`. A sound is of a kind: its weapon, a shield
hit or a ship's end, armor, or the hull. One is left out when 15 are playing,
when more than two of its kind are, or within 0.15 seconds of the last of its
kind. The port does the same (`View::volume`, `battle_view::Crowd`), but
gives a ship's end a kind of its own (see `original-bugs.md`, "Fixed rather
than kept"). `ShipExplode.aif` is in `Sound.mob` but named nowhere, so it
never plays.

## Retreats (pass 162)

**Who decides.** When a battle is set up (`0x46b050`), each side gets a
flag (`+0x39`): 1 when none of the players on it commands the battle by
hand (no player entry with `flags & 3 == 0`). The computer's goal
(`tSCAI_DestroyEverythingActionGoal`) decides retreats only for a side
with the flag, so in a battle no one plays it decides for both sides, a
person's task forces included.

**When.** The goal's slot 11 (`0x5445d0`) runs every frame. Its first
run counts each side's ships (`0x5a8490`: the ships of task forces of
kinds 1 and 5, into the goal's `+0xb0` and `+0xb2`). After that it acts
every 5 seconds (`+0x18`), with the same jitter as the shooting AI: a
third of the period in tenths and one more, so a coin flip and a roll
below 18 tenths either way, both from the global generator `0x9d8bf4`.
The time of the last decision starts at 0 (`0x543320`), by the battle's own
clock (`*(+0x38)+4`), which starts where the game's stands (32 to 45 in the
replays of Ching): so **the first decision comes as the battle starts** (the
port's came five seconds in until protocol 117).
Each time it runs slots 4, 5 and 6; slot 6 (`0x544340`) calls slot 8
and then slot 7.

**Can anyone do harm** (slot 8, `0x542a40`). A side can when one of its
task forces that is not gone (`+0x1e`), retreating (`+0x1f`) or away
(`+0x20`) has an estimated damage above nothing, indirect fire (`+0xd8`,
`+0xd9`, launchers at `+0xdc`), or is of kind 3 or 4 (fighters and
missiles in flight). When neither side can, the battle ends
(`+0x1a4`, `+0x1b5`).

**The decision** (slot 7, `0x5423f0`), for the side as a whole:

1. No retreat when the battle's planet (`+0x20`) is the capital planet
   (empire slot 85) of an empire on the side.
2. Over the enemy empires: the lowest casus belli (`0x5c0640`) and the
   highest border policy (`0x5be080`: 0 quiet front, 1 defensive front,
   2 total war, 3 holy war, 4 with no record). The inner loop's cursor is not set
   back for the side's second empire, so only its first empire is
   compared (bug 32).
3. Summed over the side's task forces that are not gone, retreating or
   away: its ships and its estimated damage (`+0xc8`). The same for the
   enemy. **Fighters in flight are task forces too** (kind 3) with an estimate
   of their own, so their damage is in the sum, though they are not in the
   count of ships (`0x5a8490`): a carrier stays while its fighters live. The
   port left them out until protocol 117
   ([plan](../plans/ching-even-battle.md)).
4. `R` is the side's damage over the enemy's, or the side's own figure
   when the enemy's is nothing.

| `R` | What happens |
|---|---|
| 0.5 or more | it stays |
| 0.25 to 0.5 | with `T` = casus belli x 0.0005 + 0.5, `left` = its ships over those it began with, and `each` = its ships over the enemy's (its own count when the enemy has none): when `left > T` it stays if `each > T`; otherwise it stays if `each >= 2`. Failing that, it rolls |
| under 0.25 | it rolls |

The roll is a number from 0 to 1 (`0x6f6610` on the global generator)
against `(1 - R) / 2` plus 0.25 on a quiet front or with no record,
0.10 on a defensive front, 0.05 in total war and 0 for policy 3. At or
under it, every task force of the side of kind 1 that is not gone,
retreating or away (nor flagged at `+0x1d`, not decoded) is marked
retreating and given a `tSCAI_GroupRetreat` order (`0x546080`).

**The estimate** (`tQuery_EstimatedDamage`, `0x5a7970`, `0x5a7e30`).
Each task force's detection AI (`0x552b00`) asks it at distance 1700
with every modifier at 1 and stores the answer at `+0xc8`, only when it
is above nothing (bug 33); "The panel" above says for which forces and
how often. The query goes to every component of every
stack that has ships. Only the weapon answers (`0x53f890`, case 5):
its accuracy at that distance (nothing past the fall-off's end, full
before its start, a straight line between) times its shots, over its
fire delay, times its damage at that distance (near, far, or a straight
line between). Missile racks (`0x5404a0`) and fighter bays (`0x540b30`)
have no such case, so a ship armed only with them counts as doing no
damage (bug 34). In a game of 1.3 they count, and a task force whose weapons are
gone counts for nothing (`battle::damage_of`, [plan](../plans/weigh-battles-1.3.md)).

**Getting away.** `tSCAI_GroupRetreat` (`0x546290`) waits 15 seconds
(`+0x5c`) and then sends a `tSCD_TaskForceRetreat` event for each task
force, whose handler (`0x53e660`) marks it away (`+0x20`). Until then
it fights and is fired at. The player's own retreat order starts the
same thing (`0x5364e0`). Only task forces of kind 1 are ever told to go (the
computer's `0x5423f0`, the player's `0x4d7550`), and the event marks no other. The
fighters they have out are task forces of their own (kind 3), so they stay, keep the
battle on and can still win it. The battle ends (`0x544d10`, checked about
every 5 seconds; see 5.11 below) when every task force of one side is
gone or away, and the other side wins.

So a general retreat does not always end a battle: system ships are not of kind 1 and stay, and an armed planet
does too. In QA's network game (GAME1686, turn 40 at Eridani, 2026-12-31), played again with a general retreat for each side at 10 s: the side
with two task forces and nothing else is away at 25 s, and the battle is decided at 26.8 and over at 36.8. The
other side's four task forces are away at 25 s too, but its three system ships keep the battle on to the end of
its clock, unless the enemy beats them or goes as well. People's battles end by the same look (`0x46caa0` calls
`0x545710` for both sides, whoever plays them).

**Afterwards** (`tCombatResultsForPlayer` slot 11, `0x468970`, case 1;
`0x526140` copies the task force's `+0x20` into the results). Each task
force that got away goes through `0x639770`:

* when its order is to settle (`+0x20` is 1), it is the local player's
  and the Colonization policy is off, the player is told
  `ColonyShipBlocked` (the task force's name is passed, but the text
  shows no value);
* its order's claim is given up (`0x49bfa0`) and the order cleared, its
  route emptied, and it is marked blocked (`tFlotilla` `+0x2c`);
* its route becomes the star it last left (`+0x2a`). One that never
  moved gets a star one lane away instead, each as likely, drawn with a
  generator seeded from the star, the owner and the turn.

While it is blocked, nothing can give it a duty (`0x49bf50`), a route
(`0x49dea0`) or clear its route (`0x49dfd0`); the player's move orders
go through the same two functions. The sector's move step (`0x49c8b0`)
clears the flag every turn, so it lasts one round of orders. The
military AI leaves a blocked task force out of its gather (`0x62e3b0`)
and gives it order 79 at the end of its turn (`0x62d5d0`), so a
computer's task force that got away is disbanded into the reserve the
next turn, while a person's flies back the way it came.

**In the port** (`battle::resolve_with_retreats`, `retreat_chance`,
`turn_back`; `TaskForce::last_star` and `blocked`, hashed only when
set). The decision runs on the resolver's clock, with the original's
period, jitter and fifteen seconds, and its rolls come from a generator
of their own. What differs:

* no battle is played by hand yet, so both sides always decide;
* the port fights over a whole star, with every planet of both sides
  there, so "the battle's planet is its capital" is "its capital is at
  the star". With allies (pass 191) bug 32 is kept: the side's empire of
  the lowest id is the one compared (in a game of 1.3 all of them are);
* ships are counted and estimated one by one; a ship in no task force
  counts but cannot go, and neither can a planet. The estimate leaves
  fighters out, as it does in the original as far as it is traced. (Until
  network protocol 85 they left with their carrier's task force. QA's GENERAL
  RETREAT at Pinell IV, 2026-12-28, was so a DEFEAT, 0 / 57, where the original has
  VICTORY, 0 / 57: the fighters beat the planet.);
* the estimate is taken again at each decision, not on the detection
  AI's own timer;
* `ColonyShipBlocked` goes to every person with the policy off;
* a blocked task force ignores `SetDuty`, `Colonize` and `AddWaypoint`
  without an error.

## Ganging up and suppression (5.10)

The Readme says a ship nobody targets gets accuracy and damage bonuses
for its direct-fire weapons, and one that two or more groups target loses
accuracy, so two task forces should gang up on one. `SpaceCombat.txt`
has the tables for it: `Base Suppression Modifiers` (accuracy and sensor
radius 0, 0.05, 0.3 and 1.0, speed 0, 0.05, 0.2 and 0.5, for unengaged,
lightly engaged, under fire and stunned), `Crew Quality Modifiers`
(Recruit 2.0 down to Elite 0.5), and the maneuver and delay values.

The sheet is never read, but the game does the Readme's rule in code. (These
notes said until 2026-12-27 that it did nothing; they had missed `0x54dfd0`.)

**The sheet.** Nothing opens it. Its file name (`0x914e78`) and its table, row
and column names (`0x914e88` to `0x9150cb`) sit between the fleet files' names
and `TaskForceRules`' strings, and no instruction or data word points at any
of them. The names before and after are used (`0x5a029b`, `0x5a047e` to
`0x5a0ca1`), so this looks like a loader left out of the build. Suppression by
level, stunned ships and crew quality do not exist.

**Who is after whom.** Each side keeps a list (its AI at `+0x8c` or `+0xf8` of
the battle, the list at `+0x50`), drawn up anew every 5 seconds give or take
the usual jitter (`0x545550`): for each task force, planet, orbital and group
of fighters with a shooter that has a target, that target. One with two
shooters is listed once, by the older: a task force by the enemy its group
attack sent it at, not by what it picked itself.

**How many are after the one who fires.** Opening an attack (`0x54e550`) counts
them (`0x54dfd0`) into the attack's `+0x48`: the enemies on the other side's
list whose target is the attacker, those in range of it, or all of them when
the attack launches missiles or fighters. `0x46f660` passes it on as the fire
query's `+0xa0`, and `0x5238c0` puts it into a missile's warhead at launch:

| Enemies after it | What changes |
|---|---|
| none | both fall-off ends doubled |
| one | nothing |
| two or more | accuracy times 0.7 |

A second count (`+0x4c`: the attacker's own side after its target) goes into
the query's `+0xa8` and nothing uses it. The other four modifiers are always 1.

* A task force firing at something it picked for itself (fire at anything in
  range, order kind 3) is not counted at all: its attack keeps 0, so it fires
  as if nobody were after it. Planets and orbitals only ever pick for
  themselves, but are counted.
* The range let off for a planet's size goes by what the attack is aimed at,
  not by whether the attacker is a planet.
* A missile that lands has -1 there, which changes nothing.
* **The list may never be drawn up.** The first wait's jitter is drawn with a
  bound taken from another timer's field (`0x544a91` reads `+0x4c` for
  `+0x68`). Where that is a tenth of a second or more below nothing, the bound
  wraps round to four thousand million: half the time the first list then comes
  at once and half the time never, over a fifth of the time in all. Nobody the
  other side fires with is then harassed.

Seen in the running original at Tania (six battles, 2026-12-27): the
defenders' first jitter was 14,004,676 seconds and their list stayed empty,
the attackers' list had eight task forces after the defenders' fleet and two
after the planet, the base's 30 missiles left with an accuracy of 0.665 and
the fleet's with 0.95 and a fall-off end of 80,000 for 40,000.

**A volley picks before it lands.** `0x46f660` makes a record for every weapon
that is ready and picks a target for each among the ships there; only then does
`0x470a30` apply them, one after another. A hit on a ship already lost is
wasted. The same goes for missiles and fighters that fly together, each group
being one task force with one attack. Thirty missiles at 18 ships, each deadly,
find about 15 of them.

**In the port** (`battle::tactics`: `list_after`, `pursuers`, `After`;
`combat::Shot::mode`, `Weapon::launched`; the volley's marks in `act`, `quarry`
and `Marks`): as above, since network protocol 70.

## When a battle ends, and missiles that lose their target (5.11)

Plan row 5.11 set the port's battles against the original's autosaves.
`crates/moo3-sim/tests/battle_compare.rs` (ignored; `MOO3_COMPARE_DIR`
may name several folders split by `;`, `MOO3_BATTLE_TURNS` picks turns)
loads each save, plays the turn and, at every star where a battle was or
where the ships changed, sets the ships and the bases left against the
next save. Over the longrun and backup saves there are 190 such stars.
Before: ships match at 94, the ships that were there before match at
143, bases at 165. The misses ran one way: at 13 planets the port
stripped the bases and the original kept them (turn 46, the New Orions'
strike on Jeloeriue star 3: the original kept the design-25 destroyer
and orbit 5's base and beam base; the port lost all five ships and every
base), and at none the other way round.

**The end check.** The goal object a side's AI is built with
(`0x5449ba`) looks at who is left (`0x544d10`) every 5.0 seconds
(`+0x3c`, `0x40a00000`), give or take a coin flip and a roll below 18
tenths from the global generator, as its other timers are drawn. It is
called first in the side's think (`0x46caa0` -> `0x545710`). If every
object of the enemy's map has gone (`+0x1e`) or away (`+0x20`) set, this
side wins (`+0x30` = 1 or 2) and the battle is over (`+0x1a4`); if every
one of its own has, the other side does. A planet's combat object
(`0x46b480`, kind 2) is made with `+0x1e` set, so an unarmed planet never
keeps a battle on (an armed one does: see "How the computer's fleets
fight"); task forces, system ships, fighters and missiles (kinds 3 and
4, `0x51f960` with `+0x1e` clear) do. A planet whose side has nothing
else is beaten at the next look, about five seconds in, and only what
was lost by then counts (`0x526140` flags the planet as beaten only when
its first ring lost something). The port fought on until the planets
were gone. Now `battle::resolve_on` draws each side's looks with the
same rolls (`next_look`, `END_CHECK`) and ends the battle on the first
that finds one side with nothing but planets; the winner is that look's.

**The ten seconds after** (`0x544d10`, read 2026-12-28). The look that sets
`+0x1a4` ends nothing yet. From the next frame on the same function counts: at half
of `+0x40` (10.0) it puts up the word (`SCHVICTR`, `SCHDFEAT`, `SCHDRAW` or, with
`+0x1b5`, `SPBTIMEO`), and at all of it moves the combat to stage 5, which closes it.
Meanwhile the sides go on thinking, flying and firing (`0x46caa0`); only the
player's mouse and keys do nothing (`0x533380`).

* It is the same when the time runs out (`0x46caa0` sets `+0x1a4` and
  `+0x1b5`), so a battle on the clock is fought for ten seconds more.
* The clock is still looked at in those ten seconds. If it runs out then, the winner
  (`+0x30`) is taken away from a battle already won.
* When nobody can do harm (`0x542a40`) the combat goes to stage 5 at once,
  without a word.
* Five recordings at Tania agree: the planet lost at 41.1 seconds and closed at 52.6, our
  fleet, the last there, lost at 47.4 at the latest and closed at 57.1. A lost fleet's outline
  stays 2 to 4 seconds more, so by eye the word seems to come sooner after it.

In the port: `battle::CLOSING`, `Film::decided`, since network protocol 77
(`PastRules::battles_stop_when_decided`). Before, a battle stopped at the look, the
word came at once, and a side that was alone when the time ran out had won.

**Missiles whose target is gone.** A missile goes off at a ship of the
task force it was sent at. When that is gone the port picked any enemy,
anywhere, and hit it at once, so a missile meant for a ship near the
star could hit a planet 85,000 away the same instant. The original's
missile (`0x550ad0`, `0x551a00`, pass 193) turns on the nearest enemy
from where it is and flies on to it; the port now does the same
(`Burst::After`), and the missile is lost when nothing is left.

After: ships match 90, survivors 141, bases 174 of 190. The bases are
right at 9 more planets (turns 38, 50, 59 twice, 60, 64, 65, 67 and 68).
Two stars got worse (turn 56 star 41, turn 59 star 33): small battles
of one or two ships whose dice now fall otherwise, as the looks draw
from the global generator. `battle::tests` checks both rules
(`a_side_with_only_planets_loses_at_the_next_look`,
`a_missile_whose_target_is_gone_flies_on`), and
`real_beaten_planets_lose_their_bases` now has a ship that is fast enough
to beat the planet before the first look.

Since then the shooting goal's 1.5-second ticks and the rest of "How the
computer's fleets fight" are ported (row 8.1). So is the
bombardment power after the strike (`ai.md`, "After the strike"). The one-turn
compare (`driver.sh compare`, longrun saves) gives the same counts before
and after.

## Open items

- The shield soak formula: which of the hit's factors are weapon-type
  modifiers (for example armor piercing against shields) is not yet tied to
  a sheet column.
- The detection AI (`0x552740`) of a battle, `0x54d910`'s rows, and the
  path finder's other obstacles (`0x5b0680`'s second list, `0x5aef10`).
- The combat scheduler's ground phase (`0x486a30`).
  The bombardment phase (`0x484dd0`) is ported
  ([ground-combat.md](ground-combat.md), "The bombardment phase").
- Column-level use inside `DEATables` and the other big loaders: the loader
  names every table, but the per-column formulas are in the economy code,
  covered by plan item 2.7b.

## Reproducing

```
python tools/re/tagscan.py moo3.exe Spreadsheets.mob out/functions.tsv out/tag_usage.tsv
python tools/re/colstrings.py Spreadsheets.mob out/functions.tsv out/col_strings.tsv
python tools/re/colreport.py Spreadsheets.mob out/col_strings.tsv out/tag_usage.tsv > report.md
```

`functions.tsv` comes from `FunctionIndex.java` (see `tools/re/README.md`).
