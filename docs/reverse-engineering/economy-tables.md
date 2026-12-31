# Economy tables: how the original reads `DEATables.txt` (plan item 3.6)

These notes come from the decompiler output and disassembly of `0x667f90`
in the GOG `moo3.exe`, which loads `DEATables.txt` once into globals. No
decompiled code is copied here. The port is `moo3_data::rules::dea`.

The formulas that use these tables are in
[`economy-formulas.md`](economy-formulas.md). The addresses below are where
each table lands, so cross-references to them find the code that reads it.

## How cells are read

The loader asks the sheet for cell `(column, row)` with fixed loop bounds
for each table. Two readers are used:

- **Integers** (`0x6e6230`, the digits at `0x6e70c0`) take every digit in
  the cell and pass over anything else, so `7x` is 7 but `-1.5` is -15 and
  `0.5` is 5. Most of the port's readers stop at the first other character
  (`atoi`), which is the same for a plain whole number. Four tables hold
  something else and are read with `all_digits`: the spies' roll modifiers
  (`MiscMissionRollMods`), `GovBaseRel` and `PopGrowth`, and `LeaderStats`,
  which nothing reads. A recording of every number the running game reads
  from text found no others ([plan](../plans/misread-tables.md)).
- **Decimals** (`0x6f3da0`) go into 48.16 fixed point with the fraction
  truncated (so 0.67 is a little under 0.67).

A cell the file does not have leaves the global at 0. A column or row past
the loop bounds is never read. Both happen in the shipped data and the
port keeps them.

## The tables

Most of the per-table globals sit in one block starting at `0x959848`.

| Table | Read | Kind | Stored at | Notes |
|---|---|---|---|---|
| `MineralTerrainMod` | 21 rows × 3 terrains | integer | `0x9599d8`, `[species][terrain]` | the file has 20 rows; row 20 is 0 |
| `MineEfficiency` | 6 columns | integer | `0x9599c0` | Very Poor to Ultra Rich: 1, 2, 3, 5, 8, 12 |
| `EcoSystemMod` | 5 rows × 2 | decimal | `0x959970` | `RareHarvestVal`, `PollutionAbsorbed` |
| `BioDiversityMod` | 5 rows | decimal | `0x959948` | `RareHarvestVal` |
| `FertilityTerrainMod` | 21 rows × 3 terrains | integer | `0x959b28`, `[species][terrain]` | the file has 19 rows |
| `FertilityEfficiency` | 9 columns | decimal | `0x959ad8 + 8 × (column + 1)` | Toxic to Lush; read with the fertility level 1 to 9, so level 1 is Toxic |
| `PopulationReq` | 8 areas × 2 rows | decimal | `0x959848 + 16 × type` | by area type, 1 = Bioharvest; rows `Employed` and `Required`. Until pass 171 the port took Spaceport as not read: the loops run while the column + 1 is below 9, with the column already stepped, so all eight load |
| `FactoryConversionRate` | 7 levels × 2 rows | decimal | `0x959ce8` | `Minerals`, `BioHarvest` |
| `BaseCapacity` | 8 areas × 2 rows | integer | `0x9598dc`, `0x959900` | |
| `BaseValues` | 24 rows | decimal | one global each (below) | |
| `BaseCost` | 8 areas | integer | `0x959924` | |
| `GovDimRet` | 11 columns | decimal | `0x95a018` | |
| `RecDimRet`, `MilDimRet` | 11 × 4 rows | decimal | `0x959d58`, `0x959eb8` | |
| `GovInfrastructure`, `GovTaxMoney`, `GovUnrestReduce` | 4 levels × 5 rows | decimal | `0x95a070`, `0x95a110`, `0x95a1b0` | Base, System, Sector, Empire |
| `MilDEA` | 3 columns × 5 rows | decimal | `0x95a250` | `Outreach` not read |
| `RecDEA` | 2 columns × 4 rows | decimal | `0x95a2c8` | `Outreach` not read |
| `IconNames` | 9 rows | text | `0x95a488` | interface only |
| `GravityEffects` | 5 × 5 | integer | `0x959c24`, `[planet gravity][preference]` | a column of `GravityPenalties` |
| `GravityPenalties` | 3 levels × 2 rows | decimal | `0x959c88`, `0x959ca0` | `Efficiency`, `Maintenance` |
| `UnrestPenalties` | 6 columns | decimal | `0x959cb8` | Content to Subjugated |
| `PortDistanceDiminish` | 4 jumps × 12 rows | decimal | `0x95a308` | only row 4 is used ([`economy-turn.md`](economy-turn.md), "What spaceports make") |
| `PollutionMess` | 20 rows × 4 | decimal | `0x95a4d0` | `SaurianAndTolerant` not read |
| `OverDriveProd`, `OverDriveRsch` | 8 ratios × every row | decimal | lists at `0x95a754`, `0x95a7b4` | |

The addresses for the decimal tables are the block base `0x959848` plus
the offset each loop uses, read from the disassembly; they are where row
0, column 0 lands. `FactoryConversionRate`'s base comes from a stack
variable, so its address is the likely one, not a confirmed one.

### `BaseValues`

Each row goes to its own global by position: the row names are not checked.

| Row | Global | Row | Global |
|---|---|---|---|
| Surplus Mineral Value | `0x97a388` | ResearchPerPop | `0x9c5278` |
| Industrial Mineral Value | `0x9d8350` | PollutionPerPop | `0x97f248` |
| Mineral Food Value | `0x9c2a50` | PollutionPerMineral | `0x9c5288` |
| RareMineralTune | `0x9c7010` | PollutionPerCementAU | `0x97ee80` |
| MineralPerPop | `0x97edc0` | BreadSurplusValue | `0x965888` |
| Surplus Bio Value | `0x9c52f8` | Commuter Trade | `0x97feb8` |
| Industrial Bio Value | `0x9d8b00` | System Trade | `0x9d7368` |
| Bio Food Value | `0x9c6000` | InterstellarTrade | `0x9c2a58` |
| RareBioTune | `0x97ad60` | SameCivDiffSpecies | `0x9bffc0` |
| BioPerPop | `0x9d8498` | DiffCivSameSpecies | `0x9c0030` |
| IndustryAUperOutput | `0x9c7020` | DiffCivDiffSpecies | `0x9d8490` |
| CementPerPop | `0x9c2458` | | |
| CementPerOutput | `0x9c5280` | | |

## Gravity

`0x6692e0` gives the gravity factor for a race on a planet:
`GravityPenalties[GravityEffects[planet gravity][preferred gravity]]`,
row `Efficiency` (or `Maintenance` when asked). The preferred gravity is
described in [`population.md`](population.md). In the shipped data a planet
one step from the preference works at 0.75 and two steps at 0.5.
