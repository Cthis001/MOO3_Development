# Regional and planetary specials

Volcanoes, rare gems, ruins, hostile microbes, splinter colonies and the
rest: the specials galaxy creation scatters over the planets, from
`Specials.txt`. Galaxy-wide specials (black holes, neutron stars,
wormholes, nebulae) are in [galaxy-generation.md](galaxy-generation.md).

This note covers how they are read, placed, found, and how their
effects reach the planet, how they are removed, how mines, caches and
ruins run out, and what event specials and splinter colonies do when
found. FLU generators feed forced labour. The Guardian's special marks
the planets it holds in the Antaran X systems.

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

Galaxy creation (`0x404780`, the call at `0x404d83`) runs `0x6c8240` on
every planet of every system, **before** the homeworlds are built
(`0x405260`). Moons get none. See "At home" below for what that means.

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

## At home

Traced 2026-12-24, after new games of the port sometimes opened with
thousands of AU.

* `0x405260` builds each homeworld as a new planet (`0x4106b0`, constructor
  `0x692ba0`), which has no specials, and `0x410b10` puts it in the place of
  the system's best planet. That planet is destroyed with the specials it
  had. If a region of it held an Antaran X (planet slot 344, `0x693e50`),
  the artifact is free again (`0x6c5f60`, `0x464da0`: only when nobody
  holds it). So **a homeworld never has a special**, and nobody can find
  later what lay there.
* The rest of the home system keeps its specials, and they are found at
  once: `0x4062d0` has the owner explore the star (`0x406820`: star slot
  52), New Orions first, then the empires in slot order. Each find is paid
  then and there, for people and computers alike. Nothing sets the treasury
  (`+0x9c`) again before turn 1: only its constructor (`0x6714a0`) clears
  it, before the galaxy is made. So an abandoned colony on **another**
  planet of the home system does open the game with its `mAddGold`, 1,000 to
  10,000 AU. A fresh game of the original shows one (`MOO3_RE/young_money/g5`,
  2026-12-28): empire 3 opens turn 1 with 3,588 AU, 3,366 of it from an
  abandoned colony on its home system's first planet, and has 2,887 AU a turn
  later. The port, from that save, has 2,887 too.
* None of these finds is told: the SitRep is shut while a game is made
  (`0x587990` at the start of `0x4c62d0`, `0x587980` at its end).
* The saves agree. In the turn 1 saves of two games (21 empires with the New
  Orions) no homeworld has a special and every special elsewhere in a home
  system is marked found. Their four abandoned colonies lie in systems
  nobody owns, unfound, and the players' treasuries are 127 to 254 AU. One
  of the four was found on turn 4: that empire went from 156 to 1,613 AU.

The port placed the specials after the homeworlds, so the homeworld could
have one too. Over 60 seeds with the install's rules at Fewer (three
shapes, 480 empires) 25 opened with an abandoned colony's money before and
16 after; at Average 34 colonies of 480 empires before (7 on homeworlds)
and 32 after (none).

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

Two IDs in the sheet are unknown to the program, `SpSenPla` (`Sentient
Planet`) and `SpRefu` (five of `RefugeeTable`'s seven rows; rows 2 and 7
are `SpEvent` with `effIdx` 0, a leader). Neither name is in the exe. What
their rows hold, and what 1.3 may do with them, is in
[sentient-planets-and-refugees-1.3.md](../plans/sentient-planets-and-refugees-1.3.md).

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

Each star's slot 67 (`0x6d7b20`, after it gathers its nebula's modifiers
and its systems' lists into a list it then throws away; see
[galaxy-generation.md](galaxy-generation.md), "What a nebula does") runs
planet slot `0x5cc` (`0x699f10`) on every planet:

1. Each of the planet's own specials, slot 9 (`0x6c4d30`): its `Effect`
   list goes on the planet's own list (`+0x50`), unless it reaches the
   empire (`Outreach` 3), when it goes on the owner's.
2. Each region's slot 87 (`0x6bff60`) rebuilds the region's list
   (`+0x70`), starting with its two specials' slot 8 (`0x6c4b10`): one
   that reaches the planet (`Outreach` 1) puts its effects on the
   planet's list, one that reaches the empire on the owner's (when the
   region's slot 33 says so), and any other (Region, System) on the
   region's own list.

On a planet nobody owns the entries are on the lists twice when the
turn's growth reads them ([population.md](population.md)).

Being found does not matter: a special works from the start. Every
planet lookup reads the planet's list and every region lookup the
region's and then the planet's, so the effects reach whatever reads those
tags there: mining, farming, manufacturing, research, recreation,
spaceport and military efficiency, farming capacity, population growth
and size, terraforming costs and the rest. No shipped row reaches the
empire.

Some tags have no reader on those lists:

* `AddReseE` (random research) is read only from the empire's lists
  (empire slot 77, `0x673a20`, and slot 208), so the region's copy never
  arrives. Ruins send theirs to the empire (below).
* `TFormVal` (ancient battle damage) is read by nothing.
* `Fortify` (caverns) is a ground combat value, and `mMaintAU` a
  maintenance cost the port does not compute yet; `AddReseP` (a cache)
  is read by nothing (the code builds `AddReseE` only).
* FLU generators give their empires' forced labour pools labourers each
  turn (`0x683560`; see [forced-labour.md](forced-labour.md)).

## Finding them

A special is found once, by the first empire to get there (`+0x18`).
Planet slot 352 (`0x697fd0`, an empire) runs slot 3 of each of the
planet's specials and then region slot 77 (`0x6bca50`), slot 2 of each of
the region's two. Both slots do nothing if the special is found;
otherwise they mark it, post `SpecialDiscovered` when the finder is the
person at this computer, and run slot 24 (`0x6c4530`) for the finder.

Slot 352 runs from planet slot 167 (`0x698050`, raise a view one step)
and slot 169 (`0x698280`, a new owner's full view). Exploring a system
reaches slot 167 only for planets the explorer had no view of (slot 168,
`0x698200`), so the first task force into a system finds its specials,
and so does an empire that takes a planet.

Slot 24 hands each `DiscoverEffect` item to the finder (`0x6b4230`):

* `mAddGold` with `+=` goes into the treasury, truncated (empire slot
  276, `0x6338a0`, adds to `+0x9c`); with any other operator it does
  nothing. Abandoned colonies are the only rows with it.
* Anything else goes on the empire's own modifier list (`+0x50`, empire
  slot 50, `0x66bc30`). Aging empties that list first (empire slot 49,
  `0x6781f0`, through `0x6b51d0`), so what a task force finds at the end
  of a turn is gone before the next turn's research reads it. The only
  such row is `RandomResearch` (`AddReseE+=(25:200)`): see bug 18.

### Event specials (`tSpecEvent`)

An event special (`SpEvent`: `Random Tech` and `RescueLeader`) starts a
random event for its finder. Its `Params` (`0x6c5c00`) give `duration`
(`+0x4c`, 1 unless given) and `effIdx` (`+0x48`), a row of the
`EffectTable` in `Specials.txt` (read by `0x6c7060` into `0x9e3734`, 12
bytes a row: `Class`, `Sitrep`, `Params`). The shipped table has two
rows: 0 is `EvLdrEnt` (report `SpecialLeader`), 1 is `EvResApp` with
`1` (report `SpecialResearch`).

Slots 2 and 3 (`0x6c5cf0`, `0x6c5d60`) find it as any special is found,
then `0x6c5dd0` makes a `tRandomEvent` (`0x6bab00`) whose effect is the
row's class (`0x67eac0`, the table at `0x9274d8`) reading the row's
`Params` (effect slot 7), sets its text, makes it last `duration` turns
and strike the finder (event slot 3), and queues it with the events
under way (`0x6bb2e0`). Last, the planet's name fields are cleared
(planet slot `0x564`) and the special loses its name and description.

So `Random Tech` completes one technology within reach on the next
turn's event step, as a random `EvResApp` event does. `RescueLeader`'s
`EvLdrEnt` (`tEntourageLeaderEffect`, `0x681960`) is a class no random
event uses: its turn (slot 4, `0x681980`) has its empire hire an
entourage leader at once (empire slot 342, `0x673340`, the same hiring
as the end of the turn's, without its chance), if a place is free.

### Splinter colonies (`tSpecSplinterColony`, slot 3 `0x6c57e0`)

A splinter colony (`SpSplCol`, a planetary special) is people already
living on the planet. Found, it looks for whoever suits the planet:

1. The start region is `+0x48` (rolled in `0..12` when it was made)
   modulo the planet's regions (planet slot `0x55c` with 0, `+0xfc`; the
   `DIV` would fault on a planet with none).
2. The climate class (planet `+0x60` slot `0x5c`, `0x6b1430`: cached per
   species, from `0x6ca800`) of the finder's species (empire `+0x80`),
   and of each species from 8 to 18 (`Metashifters` to `Gnolam`), the
   first lowest below 7 winning.
3. If that native species' class is below 4 and below the finder's, its
   people settle half the regions rounded up (`(n + 1) / 2`), from the
   start one on and wrapping: each region gets the species and race 0
   (region slot `0x58`) and `MaxPop × 2 / that count` people (slot
   `0x30` sets the people). The finder gets its rewards (slot 24),
   `SPLINCOL` is posted when the finder is the person at this computer,
   and the special and the planet are renamed `spMagnt` (`spMagntD`).
4. Otherwise, if the finder's class is below 4, region slot `0x38` gives
   the start region to the finder (slot `0x68`, `0x6bca90`: an unowned
   planet's region joins the finder's system there, made if needed),
   with the finder's species and race (empire `+0x80`, `+0x81`) and
   `MaxPop` more people (slot `0x34`). `MaxPop` becomes 0 and the
   special is found as any special is (`0x6c47d0`). The ownership check
   at the end of the turn then gives the unowned planet to the race with
   the most people (`NewColony`), so the finder has a new colony.
5. Otherwise the special and the planet lose their names.

Each way, the special is marked found.

### Antaran X (`tSpecAntaranX`)

No shipped row makes one, but the class works. Made (`0x6c5e80`, with
the maker's random stream), it takes an artifact nobody has
(`0x4648c0`: a roll among those left, `0xff` when none is) and marks it
taken by no one (`0x464d10` with `0xff`). Found (slots 2 and 3,
`0x6c5ed0`, `0x6c5f00`), after the usual discovery, `0x6c5f30` gives
the finder that artifact (`0x464d10`: taken, its technology opened, the
finder added to its holders) and checks the Antaran win (`0x464dd0`).

## The Guardian (`0x404780`, `0x6c8710`, `tSpecGuardian`)

`GuardianSpecials` has five rows, one for each Antaran X system in
order: `Unicode` and `UnicodeD` (the special's name and description),
`StarName`, `Sitrep` and `Species`. The loader (`0x6c7060`) keeps the
name ids at `0x95fff8`, the description ids at `0x960020`, the star
names at `0x96005c` and the reports at `0x960048`, but it writes the
`Species` number over the description id (`0x6c7a59`), and the table
the species were meant for (`0x960070`, in `.bss`) is never written
([original-bugs.md](../original-bugs.md) 20).

After the senate seats, if a premade design named `Guardian` exists
(`0x49f070`), an empire is made in slot 32 and `0x6c8710` runs on the
five Antaran X systems with the galaxy's random stream:

1. Each system's planets with more than five regions (planet slot
   `0x55c`) are listed.
2. If some list has any, `rng[0, n)` over the `n` systems with a list
   picks the one whose Guardian keeps an artifact (counting from the
   first list, an empty list moving the pick on by one), and
   `0x4648c0` picks the artifact, taken by no one (`0x464d10(0xff, k)`:
   marked taken, no holder added).
3. For each system with a list, `rng[0, len)` picks its planet:
   * empire slot 90 (`0x6761d0`) gives it to the Guardian; every region
     becomes the Guardian's;
   * its climate, as it is (`+0x79`, `+0x7a`) and as terraformed
     (`+0x80`, `+0x88`), becomes the ideal (`0x6ca8f0`) of the species
     in `0x960070`: always species 0;
   * a `tSpecGuardian` is made (`0x6c5f80`); with a random stream given
     it picks an artifact of its own and adds holder `0xff` to it
     (`0x464ac0`), without taking it; then its `+0x40` is set to the
     step-2 artifact in the chosen system and `0xff` elsewhere. Name
     and description from the row (so the description is the species
     number), Guard 1, Durable 100, Outreach 1, and its name string the
     row's `Sitrep`;
   * the system takes the row's `StarName` (`0x6ea130`);
   * the planet's first Antaran X special in a region (planet slot
     `0x560`, region slot `0x130` checking its two places for `SpAntarX`)
     is taken out and deleted (`0x6c5f60`: its artifact is free again if
     nobody holds it, `0x464da0`);
   * every special of the planet itself is deleted and the Guardian's
     put in their place (`+0x138` its slot 10);
   * a ship of design 0 of the Guardian's (`0x462270`) is put at the
     star (star slot `0x148`), in no task force.
4. The Guardian empire's `+0x68` is set to `0x20`.

Saved games (turns 1 to 10 of one game) show four Guardian planets (one
Antaran X system had no planet big enough), each with the species
number as its description, every region the Guardian's, no people and
no ships in its slots, held through the turns: the ownership check
does not take them away for having no people.

Found (slot 3, `0x6c6000`, after the usual discovery and reward), and
each turn from the planet's end-of-turn step, slot 16 (`0x6c6150`)
frees a found Guardian planet whose owner is 32 or 33, with no troops
(planet slot `0x274`: the live units on it) and no ship in its star's
list (star slots `0x15c` and `0x14c`): it is lost to no one
(`0x6a2c40(2, 0xff)`), every region's owner is cleared, and when its
`+0x40` is below 6 each empire below 32 with a task force at the star
(the star's list `0xe4`, the task force's owner `0x49e410`) gets the
artifact (`0x6c62b0`: `0x464d10`, which opens its technology, then the
Antaran win check `0x464dd0`), and `+0x40` becomes `0xff`.

Settling a planet the Guardian owns while it has troops fails
(`ColonyFailedGuardianPlanet`, `0x49aef0`), and the AI's settling draw
counts such a planet as free only when it has none ([ai.md](ai.md)).

## Removing them

Only terraform specials (`tSpecTerraformRemove`, `SpTerfrm`) cost
anything to remove: slot 18 (`0x6c6da0`) returns `ElimCost` (`+0x40`) and
slot 20 (`0x6c6db0`) whether the military (1) or terraforming (0) pays;
every other class returns -1 to both.

In planet slot 45 (`0x69be90`), once the build queues and the military
have their money:

1. **The cost** (slot 374, `0x6acb50`). Slot 327 (`0x6acbd0`) walks each
   region's two specials and then the planet's own: one already removed
   (`+0x19`) is deleted, the rest add their `ElimCost` to the military
   sum (slot 20 is 1) or the terraforming one (0). With both sums 0 the
   cost is 0; otherwise it is their total, capped by a twentieth of the
   planet's income (slot 34), compared unsigned. In the upkeep kept at
   the end of a turn that is the last grant alone (`economy-turn.md`,
   "Planet upkeep").
2. **Paying** (slot 328, `0x6acd70`), with what is left of the money
   available (slot 246, less the build queues' and the military's
   amounts), up to the cost. The specials that cost more than 0 are
   sorted by `Guard` (`+0x1c`, slot 5), lowest first, and paid in turn:
   slot 19 (`0x6c4f80`) takes the payment off `ElimCost`, and at under 1
   marks the special removed (`+0x19` set, `+0x18` cleared). The planet
   then forgets its name in two fields (`+0x138`, `+0x140`, `0x693ee0`).
   The last is paid what is left. A removed special keeps working until
   step 1 deletes it the next turn.
3. **Terraforming.** When category 4's step changes the climate class,
   slot 329 (`0x6acf40`) walks the specials in the same order: each rolls
   `rng[1, 101)` and goes if the roll is above its `Durable` (slot 22,
   `0x6c4e50`, which also marks it removed), or if it was removed already.
   This is every class, Antaran X and the Guardian included.

Deleting from the planet's own list (`0x43c9a0`) closes the gap while
the loop goes on to the next index with the count it started with, so
the special that moves up is skipped and the last one is seen twice.
With at most two planetary specials, as the galaxy maker places, this
comes out the same as visiting each once, which the port does.

## Running out and ruins

Each class overrides a few slots (12 to 15 copy and save it):

| Class | Slots |
|---|---|
| `tSpecDeplete` | 17 (`0x6c5060`) |
| `tSpecPortDeplete` | 17 (`0x6c5170`) |
| `tSpecRuin` | 2 (`0x6c55b0`), 3 (empty), 8 (`0x6c5620`), 9 (empty), 17 (`0x6c55e0`) |
| `tSpecTerraformRemove` | 18 to 20 (above) |
| `tSpecEvent` | 2, 3 (`0x6c5cf0`, `0x6c5d60`) |
| `tSpecSplinterColony` | 2 (empty), 3 (`0x6c57e0`) |
| `tSpecAntaranX` | 2, 3 (`0x6c5ed0`, `0x6c5f00`) |
| `tSpecGuardian` | 2, 3 (`0x6c5fe0`, `0x6c6000`), 16 (`0x6c6150`) |
| `tSpecAbandonedColony`, `tSpecCache` | none |

**At the end of the turn**, each star's slot 62 (`0x6d4bf0`, after the
treasury) runs planet slot 358 (`0x699150`) on its planets: slot 16 of
each planet special (only the Guardian's does anything), then region
slot 78 (`0x6bcc40`), whose slot 79 (`0x6bd490`) runs slot 17 of the
region's two specials. Slot 358 ends with slot 359, which reaches the
ownership check (slot 360).

* A **mine or cache** (`tSpecDeplete`, the cache table's rows are this
  class), once found, counts `Deplete` (`+0x40`) down by 1. At 0 it is
  marked removed, the planet forgets its name (`0x693ee0`) and its name
  and description ids become 0.
* A **spaceport special** (`tSpecPortDeplete`) counts down the same way,
  found or not, while the region's spaceport slot (region slot 32,
  `0x6bc950`, slot 2) holds a spaceport (kind 8).
* A **ruin**, once found, counts `Deplete` (`+0x44`) down; at 0 it is
  marked removed and keeps its name. The planet keeps it in its slots too,
  even after the special is deleted: in cthis's turn-200 save Orion III,
  Barnard I and Nilus I hold `spRuin` names with no ruin left. The original
  so goes on showing the mark and the name in the star system screen; the
  port drops them with the ruin (it does not read the slots).

Removed specials go when the planet next works out its clearing costs
(above), which only an owned planet does.

**Ruins** remember who found them: region slot 2 does the usual and then
sets `+0x40` to the finder; on a planet itself (slot 3) a ruin is never
found. Their effects skip the planet and region: slot 8, run when region
slot 87 rebuilds the region's list, puts a found ruin's `Effect` on the
finder's own list (empire `+0x50`), and slot 9 does nothing. The lists
are rebuilt in aging by `0x4ac140` (every system's slot 67), right after
the random events and after slot 49 empties the empire's list, so the
ruins' `AddReseE+=5` reaches the research points (empire slot 77) every
turn until the ruin runs out. That is the one way `AddReseE` counts.
Loading a game fills the lists too (`0x4ac6c0`), so the research expected
next turn has the 5 at once. A save holds the finder as a slot; the import
turns it into the port's empire (`original::finders`, protocol 84).

## In the port

* `moo3_data::rules::specials::planet` reads the tables (`GameRules`
  field `planet_specials`), with each cell's items as `Rollable`s.
* `moo3_sim::specials` holds `Special`, `SpecialRules` (the tables for
  one setting), `Maker::make` (`0x6c7c10`), `place_on` (`0x6c8240`) and
  `place`. `GalaxyConfig::planet_specials` turns it on; new games place
  them right before the homeworlds on their own random stream.
* `Region::specials` and `Planet::specials` keep them, and the save
  import brings in every special a save holds.
* `fog::raise` finds a planet's specials (`specials::discover`) when the
  view goes up from nothing or to full, and `specials::pay` hands the
  finders their rewards (`Empire::own_effects`, emptied when aging
  starts), and the finders their `SpecialDiscovered` reports
  ([sitreps.md](sitreps.md)). An event
  special's discovery starts its event (`events::from_special`, with the
  `EffectTable` rows in `RaceRules::special_events`); `EvLdrEnt` is the
  port's `events::Effect::Hire` (`leaders::hire`).
* A splinter colony's discovery (`specials::splinter`, when the finders
  are paid) puts the people of a finder who can live there in the start
  region, unless another empire holds the planet. A planet nobody owns
  is theirs from the next ownership check, which tells `NewColony`: for
  a find in the home system that is as the game is made, so the colony
  opens turn 1 with no output yet and the planet share of the taxes, as
  the original's first saves show. Until network protocol 95 the port
  gave the planet at once and told nothing
  (`PastRules::splinters_join_at_once`). Natives
  settle as in the original (pass 163): each of their regions names
  them (`Region::people`, a `People` of their species and race 0) and
  the planet stays nobody's. They grow there by their own species'
  rules ([population.md](population.md)), a colony ship lands only in a
  region they do not hold (`ColonyFailedNoRegion` when they hold them
  all), and under a new owner they stay who they are. The economy and
  unrest go by a region's own people too (pass 166,
  [economy-turn.md](economy-turn.md)), as do ground combat (pass 177)
  and a computer empire's choice of planets to settle (pass 180).
* On a planet nobody owns a special's entries count twice
  (`specials::copies`; see [population.md](population.md)): the lists
  are filled twice a turn and only an owner empties them in between.
* An Antaran X takes its artifact as it is made (`Maker::artifacts`,
  kept as the game's `antarans`), and its finder claims it when the
  finders are paid (`Found::Artifact`), opening its technology; the
  port checks the Antaran win each turn.
* `moo3_sim::guardian::place` makes the Guardian's planets after the
  starting ships, on the specials' random stream, when
  `FleetRules::guardian` (the premade design named `Guardian`) exists.
  The port has no empire 32: `guardian::GUARDIAN` (`EmpireId(32)`)
  owns the planets and ships, `GameState::design` gives its one design
  to battles, and with no diplomatic record it is hostile to everyone.
  An original save's Guardian planets and ships come in under the same id
  (`original::guardian`). The ownership check skips its planets. `GameState::free_guardians`
  (`guardian::freed`, `guardian::present`) runs whenever finds are
  paid, which follows both of the original's calls, and hands the
  artifact over as `Found::Artifact`. A Guardian planet is never
  settled, as an owned planet; its troops are not ported. Its ship
  fights as a ship with no task force does. In the original a star's
  system ships (up to 18) are formed into a pseudo task force, "Guardian"
  or "System Defense Ships" (`0x46bd90`, `0x525970`).
  `OriGuardianCombat` (`0x588ed0`) is not combat rules: it is the model
  name the system ships take for empire 0 or 32, from the table at
  `0x912514` (`HumSysShip`, `EthSysShip` ... `SauSysShip` by species
  family, then `OriGuardianCombat`).
* `homeworld::produce` works out the cost (`specials::elimination_cost`)
  and pays it (`specials::pay_elimination`) from what the spending left
  (`Bought::left`: the money available less the build queues'; the
  military spends nothing in the port), and after terraforming changes
  the climate class rolls `specials::terraform_survival`. The planet's
  name fields are not kept.
* `specials::end_of_turn` counts mines, spaceports and ruins down before
  the ownership checks; `specials::ruin_effects` puts found ruins'
  effects on their finders' own lists (`Empire::own_effects`) after the
  random events; the research points add the `AddReseE` adds, truncated.
* `specials::planet_effects` (slot `0x5cc`) joins the planet's
  modifiers wherever the planet's events do, and
  `specials::region_effects` starts each region's list
  (`planet_buildings::region_modifiers`).
