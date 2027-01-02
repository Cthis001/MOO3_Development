# Population: climate classes, limits and growth (plan item 3.5)

These notes come from reading the decompiler output and disassembly of the GOG
`moo3.exe`. No decompiled code is copied here. All arithmetic is in the
game's 48.16 fixed-point type (see [`combat-and-columns.md`](combat-and-columns.md)).
The port is in `moo3_sim::population`, and the tables are in
`moo3_data::rules::population`.

## Tables

`0x6c9c00` loads `habitability.txt` into one race-table object, and
`0x6b8840` loads `Population.txt`. The ones used here:

| Table | Stored as | Used for |
|---|---|---|
| `PlanetHabitability` | per species: `Temp_factor`, `Atmosphere_factor` | ideal climate |
| `PlanetRings` | `int(diameter² × 25)` for 8 rings | class limits |
| `PopCapSize` | slots 1 to 12 by planet size (slot 0 is 0) | base limit per region |
| `PopCapRing` | 8, by class | limit multiplier |
| `SubterraneanMods` | rows 1 to 12 into slots 1 to 12 (see below) | lifestyle bonus |
| `FlyMods` | 12, by `round(atmosphere / 10) - 1` | lifestyle bonus |
| `AquaticMods` | 10, by `round(temperature index / 10) - 1` | lifestyle bonus |
| `EcosystemMods` | 6: no ecosystem, then densities -2 to 2 | limit multiplier |
| `FertilityLevel` | `[density][class]`, 1 to 9 | growth rate index |
| `MaxGrowthRate` | slots 1 to 9 (slot 0 is -1) | growth rate |

Decimals are read with the fraction truncated, so 1.6 is just under 1.6 and
`1.6² × 25` comes out as 63, not 64. The shipped limits are 0, 63, 255, 575,
1023, 1600, 2303 (and 2500, which is never compared).

**Off-by-one in `SubterraneanMods`.** The loader reads rows 1 to 12
(0-based, so skipping the first) into slots 1 to 12, and the lookup is by
planet size. Slot `s` therefore holds the row labelled `s + 1`, and slot 12
is left at 0. The port keeps this.

## Climate class (`0x6ca800`)

The distance is `(Temp_factor - temperature index)² + (Atmosphere_factor -
atmosphere)²`, read from the planet (`0x6b1370`) and truncated to an
integer. The class is `i + 1` for the highest `i` in 0 to 6 whose ring limit
is below the distance; otherwise it is 0 (Paradise). Class 7 (R2) is
anything past the R1 limit. The planet caches the class per species
(`0x6b1430`). A planet marked uninhabitable (its byte at `+0x18` is -1) is
always class 7.

## Population limit (region slot 15, `0x6bc420`)

What a region holds for a species is the same for every region of a
planet, apart from what the region's own modifier list adds:

```
limit = the planet's own figure (planet slot 0x2b0, 0x698f60)
      + each moon's share       (planet slot 0x2b4, 0x699e80)
```

Both parts come from one helper, `0x6ca950`, for one region of a body:
`v = MaxPop add sum + PopCapSize[the body's regions]`, then the lifestyle
bonus from `racemodifiers.txt`'s `Environ` column (1:
`SubterraneanMods[regions]`, 2: `FlyMods[...]` by the atmosphere, 3:
`AquaticMods[...]` by the temperature index, both as terraformed), then
`× PopCapRing[class]`, then `×` a multiplier the caller passes. The
result is at least `1 + MnMaxPop add sum` of the empire it is given.
The lifestyle and class steps run only when the species' race-0 row is
in the race table.

* **The planet's own figure** (`0x698f60`) passes the species' own
  climate class on the planet, Paradise included and with no
  terraforming shift, and the `MaxPop` multipliers as the multiplier. It
  is 0 for a destroyed planet (the body's byte at `+0x18`, the planet's
  `+0x78`, below 0; see [`ground-combat.md`](ground-combat.md)). No region's ecosystem is read here.
* **A moon's share** (`tMoon` slot 34, `0x6b1e30`) sums the helper over
  the moon's own regions, each with its `EcosystemMods` value as the
  multiplier, and divides by the **planet's** size (a 64-bit integer
  divide, truncating). The class is the species' on the moon, lowered by
  the empire's `TFormRin` level (empire slot `0x358`; see
  [`terraforming.md`](terraforming.md)) but never below 1, so Paradise
  counts as Sweet Spot on a moon. The moon reads `MaxPop` add sums from
  the asking empire's own lists only: what is on the planet itself, such
  as its caves (`spCave`, `MaxPop` +2), adds nothing there (the port
  since protocol 94). So a barren moon with two regions
  adds `2 / size` to every region of its planet.

The `MaxPop` add sum and multipliers for the planet's figure come from
the region's chain without its people's own race row (region slot 41
with its flag set: the region's list, the planet's and its colony's
lists, and up through the system), plus the asking empire's lists when
the planet's owner byte is `0x20`, the Guardian's. (An earlier version of
this page said when it has no owner, which is `0xff`.)

**In the planets list** (`0x4cbc60`, `PLSRPOPU`) the most a planet holds is
slot `0x2ac` for the species VIEW BY names; at its first entry, Dominant,
for the planet's main people, and where nobody lives for the viewer's own.
Each region holds at least 1. In the port: `migration::room`, through
`GameState::planet_room`, which takes VIEW BY's species.

**In SURVEY** (`0x48ea50`) the same slot `0x2ac` is asked for the viewer's
species (on the viewer's own planet for the people most of it are, slot
`0x2a8`), but for the **planet's owner** (`+0x14`), not the viewer. On a
planet nobody owns that is `0xff`, so no `MaxPop`, `MnMaxPop` or `TFormRin`
counts, in the moons' shares either (`0x6b1e30`). So SURVEY and the planets
list can differ on one planet. On another empire's planet the owner's
technologies count. Drakka I, II and V on the turn-200 KLACKON save read
31029, 9760 and 41868 in the original and the port
(`GameState::survey_room`).

**Who asks, and what the port does** (all through region slot 15):

| Who | Asked for | The port |
|---|---|---|
| Planets list `0x4cbd8c` | VIEW BY's species, the viewer | same (`planet_room`; regions with people: "The cache" below) |
| SURVEY `0x48ed53` | the viewer's or main species, the planet's owner | same (`survey_room`) |
| Planet screen, Statistics `0x573274` | the viewer's own species, the viewer; own planets only | same (`planet_room`) |
| Planet slot 174 `0x695b60` (crowding, Demographics), migration mark `0x698d70`, governor `0x64503f` | own planets: the owner | same (`crowding_for`) |
| Growth `0x6bcd99`, spill `0x6b69f4`, emigrants `0x6b72e6` | the region's people, the empire holding it | same since protocol 36 (below) |
| Planet pull `0x6b7d7c` | the leaving region's people and holder | same since protocol 36 |
| Weight of a region to settle in `0x6b6b5f`, region pull `0x6b81bc` | the empire holding **that** region | the port asks for the migrants' empire where nobody owns the planet: its technologies count on the moons there. Not changed |
| Region pull, an empty region (`0x6b81bc`, species `0xff`) | a moon's share is 0 for species 21 and up (`0x6b1e30`) | same since protocol 66; the region remembers it ("What an empty region remembers" below) |
| Colony value `0x6c1ed8` (computer players' colony targets, homeworld search) | the race and empire that looks | `colony_regions` still adds the empire's `MaxPop` and `MnMaxPop` to the planet's own figure. Not changed |
| Damage to a region `0x6c10b7` | the region's people and holder | `migration::rooms` counts no technologies on a planet nobody owns: the moons' shares miss the holder's. Not changed |
| Region development `area_sites` | own planets only | nothing to differ |

The three not changed are rules of the turn that the saves at hand cannot
settle: they only weigh what is then drawn by dice, or need a battle. They are
read from the program. A moon also keeps the last share it worked out, by
species and empire (`+0xac` to `+0xb0`), so a new technology may count late
there; the port does not.

**The ecosystem is a modifier, and only on owned planets.** Region slot
85 (`0x6c0040`) puts `MaxPop × EcosystemMods[density]` on the region's
own list when that value is not 1. Only planet slot 47 (`0x699cf0`) runs
it, from the owning empire's pass over its planets (`0x4ac140`). So on
an owned planet a region's limit is `own figure × ecosystem + moons`,
and on a planet nobody owns, natives' included, the ecosystem does not
count. The saves bear both out to the last digit (below).

**The cache.** The region keeps the last limit worked out for its own
species and owner at `+0xa0` (-1 when made, and again whenever slot 85
runs). While it is 0 or more and the region's species is below 22, slot
15 returns it **whoever asks**: an empire asking what its own species
could hold in another people's region gets that people's limit. On a
planet nobody owns only the start of the next turn resets it ("What an empty
region remembers" below).

`+0xa0` was not found in what a save holds, so a game just loaded has nothing
remembered, and slot 15 works every region out for the species asked for,
lived in or not. Growth asks for each region's own people (`0x6bccc0`), so
after the next turn the lived-in regions are remembered again. QA's figures
from the turn-200 KLACKON save, just loaded, are the first kind: Alahain-B II,
all lived in, reads 6, 10, 18 and 23 for four species. All eight figures read
there match the port.

**Asking who lives there makes the regions remember.** Planet slot `0x2a8`
(`0x6958a0`, the people most of the planet are) works out the whole of slot
`0x2b8` (`0x695b60`), which asks each region for its own species and the
planet's owner. That is the question slot 15 keeps the answer to (at the end of `0x6bc420`,
when the species is the region's and the empire its `+0x8`). So on an empire's
planet, and in a region of natives nobody holds, the limits are remembered from
then on. A region an empire holds on a planet nobody owns stays forgotten: the
question names nobody. Who asks slot `0x2a8` first on a save just loaded:

| Screen | Before the limit is asked | The limit shown |
|---|---|---|
| Planets list `0x4cbc60` | yes, for every line made: it opens on Dominant (`0x4c7e40`), and a line of a planet with an owner names its main people first (`0x4ca400`) | the regions' own people's, whatever VIEW BY names |
| Planet screen `0x572b30` | yes (`0x5731ba`) | the same |
| SURVEY of the viewer's planet `0x48ea50` | yes (`0x48ebc1`) | the same |
| SURVEY of any other | no, only after it (`0x48ee2e`, for DOMINANT POPULATION) | the species asked for the first time, the regions' own people's from then on |

The Planets list of the turn-200 KLACKON save, just loaded, bears this out: all
110 planets QA read there (2026-12-27) match the port, five of them under three
species of VIEW BY. An **empty** region always goes by the species asked for,
and the empire asked for is the viewer, so on another empire's planet the
viewer's technologies count in the moons' shares (`0x6b1e30`) and the owner's
in the planet's own figure: Persea V 15, Pinell V 41, Rigil-B II 71
(`PlanetLists::asked_by`).

SURVEY of the Muror's Alahain-B I bears out its row: on that save just loaded the
running original reads 66020 the first time and 52488 every time after, on two
loads (QA, 2026-12-27). So does Pinell V of a KLACKON save at turn 207: 69979, then
66767, in the original and in the port (2026-12-31).

**What counts as another look.** SURVEY is made anew when another planet or the
star was picked, after the FORCES tab, and when the system is opened again. A
click on the planet it already shows makes nothing (`0x48ff40`), and a screen
over it leaves it as it is. The Planets list makes only the lines in view, as they
come into view (`0x705590`), so a planet nobody has scrolled to is still
forgotten. Two things ask every planet at once: a first sort by race, and by
fertility while VIEW BY is Dominant (`0x4cd940`). Not in the port: a second sort by
these, which asks only planets the first leaves equal, and a sorted list of planets
in a diplomatic offer (`0x5b9630`).

**Does a look reach the turn?** No. The figure is the planet's own, and the turn
asks the same slot 15, but each turn is played from the snapshot of the game: the
turn's start (`0x4d0a36`'s function) destroys the planets (`0x4ac5c0`) before the
orders (`0x4ac530`), and the figure is not in what is read back
([`turn-and-multiplayer.md`](turn-and-multiplayer.md), "After a reload"). So what a
player looked at before END TURN is forgotten. Read from the program, not watched.

**The port** keeps no figure in the game. It works each limit out when asked, by
the table above while a loaded original save has not been turned
(`GameState::just_loaded`). Which planets have been asked is kept by the screens
(`Hud::ask_planets`, `SystemView::asked`) and forgotten with the turn or the game.
So a look changes no turn, and no other player's game. A save of the port's own
does not forget ([`original-bugs.md`](../original-bugs.md), row 36).

**What an empty region remembers.** Migration weighs every region of the
planet it has picked (`0x6b7fb0`), asking slot 15 for the region's own species
and holder. Both are `0xff` in an empty region, so the question is the region's
own and the answer is kept: `PopCapSize` by the planet's size plus `MaxPop`,
with no climate class, no lifestyle and no moons. Settlers who then move in
(`0x6be030` and region slot 22 leave `+0xa0` alone) make the species one below
22, and slot 15 goes on giving that figure for them, whoever asks.

It lasts until the next turn starts. Step 4 of a turn empties the map and reads
it back from the snapshot (`0x4ac0a0`, `0x4ac100`), and a region just made
remembers nothing; growth then asks for its people's own limit. So it shows in
the screens for one turn, on any planet with a region settled by migration that
turn, and it counts when a later lot of the same turn weighs the region again.

Seen on Alzirr I and II of the turn-200 KLACKON save (QA, 2026-12-27), where the
Muror send 0.05 people a turn to each: each group shrinks and is gone after six
turns, as another lands. A turn on, Alzirr I (7 regions) has five settled earlier
(3.08 each, by the Muror's technologies), one just settled that says 7 and one
empty; Alzirr II (5 regions) has three (5.39), one that says 6 and one empty:

| VIEW BY | Alzirr I | Original | Alzirr II | Original |
|---|---|---|---|---|
| Dominant | 15.4 + 7 + 3.12 = 25.5 | 26 | 16.2 + 6 + 5.39 = 27.6 | 28 |
| Humanoid | 15.4 + 7 + 2.19 = 24.6 | 25 | 16.2 + 6 + 3.77 = 25.9 | 26 |
| Geodic | 15.4 + 7 + 7.55 = 30.0 | 30 | 16.2 + 6 + 7.81 = 30.0 | 30 |

**The growth spill leaves the same behind.** Its first pass asks every region an
empire holds how full it is (`0x6b69f4`), for the region's own species and holder,
unless it grew by more than 0.02 that turn. An empty region has not, so it keeps
the answer for no species, and growth that moves in (pass 2, `0x6b6340`) finds it
there. It is how a young colony spreads, so its most people drop for one turn each
time. Weighing where the growth goes (`0x6b6b5f`) asks for the settlers' species, not
the region's, and leaves nothing. Seen on Tiam II of a KLACKON save at turn 6 (QA,
2026-12-28): 80 just loaded, 76 a turn later, when 0.1 of its people had moved to a
second region ([plan](../plans/young-colony-figures.md)). In the port since protocol 82;
until then only migration's settlers counted.

In the port: `Region::remembered`, not hashed, since it follows from the turn.

## Growth (`0x6bccc0`)

Per region, for the region's own species and race (`+0x18`, `+0x19`),
when the population `P` is above 0:

- `fertility = FertilityLevel[density][class]`, or 1 when the population
  has no region (density -4). `rate = MaxGrowthRate[fertility]`. The
  class is the region's species' on the planet.
- `L` is the limit above for the region's species and owner, and
  `L' = L + L / 10`.
- `food` is the weighted share of food needs met: `(x × BioFood + y ×
  MinFood) / (BioFood + MinFood)`. The weights are the region's race's
  `racemodifiers.txt` columns divided by 100, and `x`, `y` are the met
  shares the caller passes.
- **Fed** (`food` at least 0.5): if `food < 1`, `rate ×= (food - 0.5) × 2`.
  Then `rate = rate × mPopGrow multipliers + mPopGrow additions`, and
  `r = rate × (L - P) / L'`.
- **Starving** (`food` under 0.5): `rate = (MaxGrowthRate[9] +
  MaxGrowthRate[1] - rate) × (food - 0.5) × 2 × 5`. The 5 is a constant set
  at start-up. Then `rate = (rate + StrvRate additions) × StrvRate
  multipliers`, and `r = rate × (1 - (L - P) / L')`. A starvation flag is
  set.
- `delta = r × (P + L' - L)` goes to the population (vtable slot `0x34`,
  which empties a region left with under 0.0008; the port kept such a region
  until protocol 65).

So a fed population grows fastest when small and **stops at the limit
itself**; above it the population shrinks. The tenth over the limit only
shapes the curve. (Until pass 163 the port had `L' - P` in `r`, which let
people grow a tenth past the limit.)

The `mPopGrow` and `StrvRate` entries come from region slot 41
(`0x6c0160`) with its flag clear: the region's own list (`+0x70`: its
specials that reach no further, its areas, buildings and unrest state),
**the region's people's own race row** (`0x6cab60` with the region's
species and race), then the planet's chain (planet slot 46, `0x6a1f20`:
with a colony, the planet's list `+0x50` and the colony's `+0x258`; then
the system's). An empire's picks are part of its people's row, not of
the planet's chain, so another people on its planets does not get them
(pass 166, [`economy-turn.md`](economy-turn.md), "Whose race counts").

### The other "growth" function weighs a destination

[`economy-formulas.md`](economy-formulas.md) describes `0x6b6aa0` (bands
from `PopulationGrowthPlanet`, multipliers from `PopGrowth`) as growth.
It is not growth, and it is not dead code as this section used to say:
its caller, `0x6b6340`, calls it from blocks the decompiler marks
unreachable, but the disassembly shows the call. It gives each region a
weight as a place for another region's growth to settle
([`migration.md`](migration.md)). Two of its three bands do not depend
on the population at all (`L - 0.9 L` and `L - 0.75 L`). Growth itself
is `0x6bccc0`.

## Homeworlds (`0x405260`)

For each empire, the original:

1. Scores every system (`0x405ff0`). A system where an empire already has
   a presence (star slot `0x6c`) scores 0. Each planet adds its score
   (planet slot `0x264`, `0x6a81e0`, called with mode 2), and the system
   only counts if a planet is at least `MinHomeworldSize`. The best planet
   is the one with the highest score above a per-species threshold
   (`IdealValues`). See `galaxy-generation.md`, "The home system swap".
2. Takes the system with the highest total whose best planet's size is
   between `MinHomeworldSize` and 3 more (`0x406180`), and swaps it to the
   empire's starting star (`0x40ff40`). The homeworld replaces that best
   planet.
3. Builds the homeworld from a template (`0x410c90`, `0x4106b0`; see
   [`star-system-generation.md`](star-system-generation.md)).

The planet score in mode 2 is the sum over regions of the region's AI
evaluation (region slot `0xfc`, `0x6c1ea0`: a sum of four squares, two of
them from DEA formulas) times the square of a gravity factor:
`GravityPenalties` row `Efficiency` at column `GravityEffects[preferred
gravity][planet gravity]` (both in `DEATables.txt`; a planet one step off
the race's preference works at 0.75, two steps at 0.5). The preferred
gravity is the column with the highest `PlanetaryGravityModifier` in
`habitability.txt`, first on a tie (`0x6c9c00` stores it, `0x6ca930`
reads it); it is also the gravity a template with `Gravity` -1 gives the
homeworld.

Two smaller findings from `0x4106b0`: with four regions or more, the fourth
region's ecosystem gets one denser when the planet's biodiversity is 3, and
one sparser when it is 1. The race record's minerals and biodiversity bytes
(`+6`, `+7`) override the template's when set.

**In the port** (`moo3_sim::homeworld`), the search and the swap are
ported (2026-12-18). Only when no system scores above 0 does the homeworld
stay in the starting star's own system, replacing the planet of homeworld
size (`MinHomeworldSize` to 3 more) with the highest population limit for
the race, any planet if none is that size, or orbit 3 of an empty system.
The rest follows the original: template row by species family and
difficulty, the climate jitter, the preferred gravity and the fourth-region
tweak.

## Growth each turn

Each star's slot 62 (`0x6d4bf0`) runs planet slot 358 (`0x699150`) for
**every** planet, owned or not, in the turn's "aging the galaxy" phase.
It works out the two food shares from the colony's ledger (1 unless
short; a planet nobody ever owned has an empty ledger, so its people are
fed, while one its owner lost keeps its last ledger, and its people can
starve by it: plan 9.6),
runs each region's growth, and adds the changes up in the colony
(`+0x1d8`).

The port does the same for every planet with people. Each region grows
by its own people's rules: the owner's, or those of another people
living there (natives; see [`planet-specials.md`](planet-specials.md)).
Growth runs after the economy and after colony ships land, in each
star's turn (pass 164; the order is in [`migration.md`](migration.md)).
So the economy sees the population from before the turn's growth: in
the saves, a turn's cement (`CementPerPop` times each region's
population) is exactly the previous turn's regions times the rate. Food
comes from the ledger the economy has just written (see
[`economy-turn.md`](economy-turn.md)): `x` and `y` are the shares of bio
and mineral food needs that were met.

A colony grows on the turn it lands. Its planet's lists were filled
before the landing, so for that turn they are an unowned planet's: every
special counts twice (below) and the limit is not scaled by the region's
ecosystem. Two landings in the saves give exactly the port's figures.

### Whose technologies count on a planet nobody owns

Growth (`0x6bccc0`) asks the region's limit (`0x6bc420`) for the empire
that holds the region (`+0x8`), also when the planet has no owner. That
empire's `MaxPop`, `MnMaxPop` and `TFormRin` count in the moons' shares
(`0x6b1e30`) and nowhere else: `0x6bc420` adds an asker's `MaxPop` to the
planet's own figure on the Guardian's planets only, and `0x698f60` reads the
`MnMaxPop` of the planet's owner. How fast people grow reads the planet's
own chain only, so the holder's `mPopGrow` does not count until the planet is
its own. Natives have no holder and read neither. The port:
`homeworld::grow`, `PlanetLists::terms`.

Until network protocol 35 the port counted the holder's `MaxPop` in the
planet's own figure too. On the original's saves, held regions with people on
planets nobody owns, a turn played by each rule against the next save, all
regions and those where the two rules differ:

| Saves | All, before | All, now | Differing, before | Differing, now |
|---|---|---|---|---|
| Turns 196 to 200 | 103 of 137 | 123 of 137 | 2 of 28 | 22 of 28 |
| Turns 201 to 205, one game | 116 of 192 | 152 of 192 | 5 of 72 | 41 of 72 |
| Turns 201 to 204, another | 84 of 154 | 113 of 154 | 4 of 64 | 33 of 64 |
| Sixteen turns from 30 to 100 | 448 of 572 | the same | none differ | |

Eleven regions agreed before and do not now. The save records migrants that
turn on the planet of every one of them, and migrants come by dice. Test:
`saved_held_regions_leave_the_holders_technologies_out`.

### Specials count twice on a planet nobody owns

The modifier lists are filled twice a turn: `0x4ac140` runs from the
step after the orders (`0x4ac530`) and from the ageing step
(`0x4ac190`). Each time every system's slot 67 puts every planet's
specials on the planet's and the regions' lists again. An empire empties
its own planets' lists before the second filling (empire slot 49 at the
top of `0x4ac190`, passed down to each planet's slot 49, `0x699c70`, and
each region's slot 84), so on an owned planet each special is there once
when growth runs. Nothing empties a planet nobody owns then, and in the
saves natives under a special that slows growth grow by its multiplier
**squared**, turn after turn (`spPoll`, `mPopGrow × 0.74` on the planet:
0.5476; `spMicrb`, `× 0.33` on one region: 0.1089). What empties those
lists once a turn was not found. The port counts a special's entries
twice wherever a planet has no owner (`specials::copies`;
[`original-bugs.md`](../original-bugs.md), row 35). In a game of version 1.3 it
counts them once (`RaceRules::specials_once`).

A planet where nobody lived before a colony landed is the exception: planet
slot 46 (`0x6a1f20`) reads the planet's own list (`+0x50`) and its colony's
only with a colony record (`+0x15c`), which the ownership check makes
(`0x6923c0`) once people live there. So on the turn of the landing its
planet-wide specials do not count at all; its regions' own still count
twice (`PlanetLists::bare`). One landing in the saves, under `spPoll`, shows
it.

### Checked against the saves

Five autosaves of one game, a turn apart, give four turns of growth for
15 native regions on five planets nobody owns (three species, with and
without moons, one under a planet-wide special and one region under its
own) and for every owned region. The port, started from each save, gives
all 60 native figures exactly, and every owned region exactly on the
turns where no people moved between regions. The test
`saved_natives_come_in_and_grow_as_saved` repeats the native check on
whatever saves the install has. The owned regions that differ are
migration ([`migration.md`](migration.md)): on those turns the third of
the colony's five figures at `+0x1d8` is not 0 and equals what moved,
and a new colony's growth turns up in a neighbouring empty region.

## Region buildings (plan 9.6)

The region's own list also holds its buildings' values (region slot 87,
`0x6bff60`), and growth and the limit read it. Two shipped rows count
there: the Residential Metroplex (`MaxPop` +1) and Mass Vertical
Urbanization (`MaxPop` +2). No area building and no unrest state has a
row that growth or the limit reads.

Four more raise the **ecosystem** of their region (`EcoSystm` +1 each):
the Bioorganic Monitoring Station, the Regional Weather Controller, the
Moisture Regulators and the Bioregeneration Enhancers. Region slot 78
(`0x6bcc40`, in the star's turn, before growth) runs `0x6bd500`: the
region's own ecosystem (`+0x2c`) plus the adds, at most 2, goes to
`+0x30`, which fertility, the limit and the farms' output read. In 71
autosaves all 285,065 regions hold that sum (317 of them raised).

The port left both out until plan 9.6, so built-up planets filled too
early and their people spilled onto poor neighbours. With them the New
Orions' homeworld grows by the original's figure in nearly every region
from turn 31 to 98.

## Still open

- The galaxy-wide home-system choice and swap, once the region evaluation
  (`0x6c1ea0`) can be ported with the DEA formulas.
- Migration and its target planets are ported
  ([`migration.md`](migration.md)).
