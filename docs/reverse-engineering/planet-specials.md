# Regional and planetary specials

Volcanoes, rare gems, ruins, hostile microbes, splinter colonies and the
rest: the specials galaxy creation scatters over the planets, from
`Specials.txt`. Galaxy-wide specials (black holes, neutron stars,
wormholes, nebulae) are in [galaxy-generation.md](galaxy-generation.md).

This note covers how they are read, placed, and how their effects reach
the planet. How they are discovered, how terraforming and military
action remove them, and the Antaran X and Guardian specials are still to
come.

## Reading the tables (`0x6c7060`)

| Table | What is kept |
|---|---|
| `Region Specials Chance` | Seven rows, `Green0` to `Black`, each with the chance of two specials, of one, and of none. Each cell is multiplied by the specials setting's regional modifier and rounded, three a row at `0x95ff8c`. |
| `Regional Specials Modifiers` | `FewerMod` (0.5) and `MoreMod` (1.33): the first value of the setting's row. |
| `Regional Specials` | Each row's index pushed `SpecChnc` times onto a list (`0x95fb98`, count `0x95fb94`). |
| `Planetary Specials Modifiers` | `FewerMod` (-1) and `MoreMod` (1): the setting's first value, kept at `0x95fff0` (0 for Average). |
| `Planetary Specials` | The same weighted list (`0x95fba4`, count `0x95fba0`). |

The jump tables (`CacheTable`, `RuinsTable`, `SlaveRacesTable` and the
unused `RefugeeTable`) are read by name when a row jumps to them.

## Placing them (`0x6c8240`)

Galaxy creation (`0x404780`) runs `0x6c8240` on every planet of every
system, after the homeworlds are built. Moons get none.

1. The climate class: `0x6ca800` with the point (50, 50), that is the
   squared distance of the planet's temperature index and atmosphere from
   50 and 50, compared with the `PlanetRings` limits (0 Paradise to 7).
   Class 0 counts as 1, and class `c` reads chance row `c - 1`.
2. For each region while the planet has fewer than two specials: roll
   `u` in `[1, 100]`. At most the row's first chance: two tries at a
   regional special. Else at most the second: one try. A try (`0x6c8460`)
   draws evenly from the weighted list and makes that row's special; one
   that makes nothing still used the try.
3. With fewer than two specials, roll in `[1, n)` with `n` 21 for none
   yet and 11 for one (`0x92d740` holds 21, 11, 9, 7). At most the
   planetary modifier plus 4 gives a planetary special, drawn evenly from
   its weighted list and kept on the planet (`+0x12c`).
4. Each special's id (its `Unicode` tag) goes in the planet's two slots
   at `+0x138`.

With the shipped tables the "two specials" chance is 0 in every row, so a
region gets at most one. At Average a region on a near-ideal planet has a
20 in 100 chance and a `Black` one 1 in 100; a planet with no regional
special gets a planetary one 4 times in 20.

The sample saves match the Fewer setting, which is START NEW GAME's
default: about a quarter of the planets have a regional special and a
sixth a planetary one. The port's new galaxies give the same shares at
Fewer.

## Making a special (`0x6c7c10`)

The row's `ID` picks a class from the table at `0x92d680`, whose
factories build it:

| Index | Class | Object | What it reads from `Params` |
|---|---|---|---|
| 0 | `SpGenerc` | `tSpecialImp` | Nothing |
| 1 | `SpTerfrm` | `tSpecTerraformRemove` | `ElimCost` (`+0x40`); `MilCost` sets `+0x44` to 1, `TerrCost` to 0 |
| 2 | `SpPrtDep` | `tSpecPortDeplete` | `Deplete` (`+0x40`) |
| 3 | `SpDeplet` | `tSpecDeplete` | `Deplete` (`+0x40`) |
| 4 | `SpRuins` | `tSpecRuin` | `Deplete` (`+0x44`); `+0x40` starts at -1 |
| 5 | `SpCache` | `tSpecialImp` | Nothing |
| 6 | `SpEvent` | `tSpecEvent` | `duration` (`+0x4c`, 1 unless given) and `effIdx` (`+0x48`, its event effect's tag at `+0x40`), read with no random generator |
| 7 | `SpAbnCol` | `tSpecAbandonedColony` | See below |
| 8 | `SpSplCol` | `tSpecSplinterColony` | `MaxPop` (`+0x40`, 1 unless given); then `+0x48` is rolled in `[0, 12)` |
| 9 | `SpFLUGen` | FLU generator | `Species` (`+0x40`), `Race` (`+0x44`); `MinValue` draws `+0x48` evenly from `MinValue - 1` to 8 |
| 10 | `SpAntarX` | `tSpecAntaranX` | Only one a galaxy (`0x95fff4`) |
| 11 | `SpGuardn` | `tSpecGuardian` | |

The base (`0x6c4490`) starts `Guard` (`+0x1c`) at 0, `Durable` (`+0x20`)
at 50 and `Outreach` (`+0x24`) at 0 (Region). The maker then sets the name
and description ids (`Unicode` at `+0x8`, `UnicodeD` at `+0x10`), `Guard`,
`Durable`, and `Outreach` (`Planet` 1, `Region` 0, `System` 2, `Empire`
3), and rolls `Effect` onto `+0x28` and `DiscoverEffect` onto `+0x34`.

Any other `ID` makes nothing, except:

* `SpJumpTb`: roll `JmpTblMods`' `NumDice` dice of `DieSize`, plus
  `JumpMod`, and make the jump table's row headed by that number, or its
  first row when none is (`0x6c7ae0`). With no dice it draws a row by
  `SpecChnc` instead (the FLU generator's slave races). The special keeps
  the jumping row's `Guard` and `Durable`; jump tables have no `Outreach`,
  so it reaches its region. A cache rolls 1d4 + 1, so `CacheTable`'s row 1
  comes only from a 5, which no row has.
* `SpMagCiv`: on a planet of size over 1, the species from 8 to 18 with
  the best climate class settles region 0 with `rng[10, (size + 1) x
  10) / 10` people when that class is under 4, and a generic special is
  made. No shipped row uses it, so the port leaves it out.

### Abandoned colonies (`0x6c51f0`)

`SmChance`, `MdChance` and `LgChance` (50, 35, 15), `SmMulti`, `MdMulti`,
`LgMulti` (1, 2, 4 unless given) and `mAddGold`, which goes on the
discovery list. Then `u` is rolled in `[1, total]`: under `SmChance` is
small, under `SmChance + MdChance` middling, else large, and the first
discovery effect is multiplied by that size's multiplier.

### Reading a cell (`0x418880`, `0x418560`)

Quotes and spaces are taken out, and the cell is split at commas. Each
item splits at `=`; the character before it is the operator if it is one
of `* + - / < >`, else `=`. A number is read as fixed point. A range
`(low:high)` is scaled by 10 to the most decimals either end is written
with (so `0.10` counts two), each end is multiplied by that in fixed point
and truncated, and the roll is `[low, high)` divided by the scale. With
no random generator a range is dropped.

## What they do each turn

Each system's slot 67 (`0x6d7b20`, after its nebula's modifiers and its
task forces) runs planet slot `0x5cc` (`0x699f10`) on every planet:

1. Each of the planet's own specials, slot 9 (`0x6c4d30`): its `Effect`
   list goes on the planet's own list (`+0x50`), unless it reaches the
   empire (`Outreach` 3), when it goes on the owner's.
2. Each region's slot 87 (`0x6bff60`) rebuilds the region's list
   (`+0x70`), starting with its two specials' slot 8 (`0x6c4b10`): one
   that reaches the planet (`Outreach` 1) puts its effects on the
   planet's list, one that reaches the empire on the owner's (when the
   region's slot 33 says so), and any other (Region, System) on the
   region's own list.

Being found does not matter: a special works from the start. Every
planet lookup reads the planet's list and every region lookup the
region's and then the planet's, so the effects reach whatever reads those
tags there: mining, farming, manufacturing, research, recreation,
spaceport and military efficiency, farming capacity, population growth
and size, terraforming costs and the rest. No shipped row reaches the
empire.

Some tags have no reader on those lists:

* `AddReseE` (random research, ruins) is read only from the empire's
  own list (empire slot 77, `0x673a20`, and slot 208), so a special's
  research never arrives. Its `DiscoverEffect` is another matter (part 3).
* `TFormVal` (ancient battle damage) is read by nothing.
* `Fortify` (caverns) is a ground combat value, and `mMaintAU` a
  maintenance cost the port does not compute yet; `AddReseP` (a cache)
  is read at `0x64ff56` and `0x66ebc5`, not traced or ported yet.

## In the port

* `moo3_data::rules::specials::planet` reads the tables (`GameRules`
  field `planet_specials`), with each cell's items as `Rollable`s.
* `moo3_sim::specials` holds `Special`, `SpecialRules` (the tables for
  one setting), `Maker::make` (`0x6c7c10`), `place_on` (`0x6c8240`) and
  `place`. `GalaxyConfig::planet_specials` turns it on; new games place
  them right after the homeworlds on their own random stream.
* `Region::specials` and `Planet::specials` keep them, and the save
  import brings in every special a save holds.
* `specials::planet_effects` (slot `0x5cc`) joins the planet's
  modifiers wherever the planet's events do, and
  `specials::region_effects` starts each region's list
  (`planet_buildings::region_modifiers`).
