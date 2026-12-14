# The original's broken behavior

Some parts of Master of Orion 3 do not do what their data, their screen or
the manual says. The rewrite keeps the original's behavior for now, so
games play the same way. This list records each such case for fixing
later.

Each entry gives what goes wrong, where it is in `moo3.exe`, how the port
keeps it, and where the full write-up is. Add an entry whenever a pass
finds another one.

| # | What goes wrong | Where in the original | How the port keeps it | Write-up |
|---|---|---|---|---|
| 1 | **The unrest budget item buys nothing.** The finance screen's unrest slider takes money, but its reduction lands on each planet's modifier list. That list is cleared at the start of aging, before any region reads it. | Budget `0x679ae0` (end of empire slot 78) writes `MdUnrest-`; empire and planet slot 49 clear the list | `moo3_sim::budget` takes the money and leaves unrest alone | [ui-layouts.md](reverse-engineering/ui-layouts.md), finance budget |
| 2 | **Every star gets its lower-bound mass.** The mass is meant to fall between the luminosity table's lower and upper bounds, but the random term goes into the wrong variable. A random number is still drawn. Heavier stars would give larger planets, shorter lives and shorter years. | Star generation, step 6 of the star build | Kept behind a rules switch, `StarMass::LowerBound` (the default) | [star-system-generation.md](reverse-engineering/star-system-generation.md) |
| 3 | **Armor that is worn away passes the whole hit to the hull.** When a hit is at or above the armor's points, the armor goes to zero, and then that zero is taken off the damage. | Armor step of the hit, before the hull at `0x53f6fe` | Ported as is in `moo3_sim::combat` | [combat-and-columns.md](reverse-engineering/combat-and-columns.md) |
| 4 | **Research money wraps past 65,535 AU.** Buying research points divides a 32-bit amount shifted left by 16, so spending of 65,536 AU or more wraps. | Research purchase, `OverDriveRsch` tiers (`0x6a1490`) | Ported with the same wrap | [economy-turn.md](reverse-engineering/economy-turn.md) |
| 5 | **Spy risk ignores casus belli and relations.** The risk sum is meant to add -3 to 3 for each band, but it compares band numbers (0 to 16) with relation values such as 170, so both always add 0. | Risk `0x689810` (spy office slot 11) | Both terms are 0 in the port | [spies.md](reverse-engineering/spies.md) |
| 6 | **Military spending never changes unrest.** The unrest table has rows for spending over the cap and under the floor, and the under-floor row reuses the over-cap value. Nothing calls the unrest adder with those kinds, so neither applies. | Unrest adder `0x685c50`, kinds 13 to 17 (no callers) | Not applied | [government-unrest-research.md](reverse-engineering/government-unrest-research.md) |
| 7 | **Social sect forced labourers never ease unrest.** The planet's kind 7 labourers would each take 5 unrest off, but the forced-labour lottery gives kind 7 a weight of 0. | `0x699630` (planet vtable `+0x59c`) | Not applied | [government-unrest-research.md](reverse-engineering/government-unrest-research.md), [forced-labour.md](reverse-engineering/forced-labour.md) |
| 8 | **Sensor ranges are never read.** The planet's sensor and task force stealth exist, but no code asks for them. What an empire sees comes from where its ships and planets are. | Planet sensor slot; `tFlotilla` `+0x2c` | The map shows other empires' task forces only where you have a task force or a planet | [fog-of-war.md](reverse-engineering/fog-of-war.md) |
| 9 | **A terraforming step moves the same amount each time.** Once one step is paid, every further whole step moves the first step's remainder `r` again, while the price goes up. | Terraforming spend loop | Ported as is | [terraforming.md](reverse-engineering/terraforming.md) |
| 10 | **Two lane-placement checks are off.** Lanes to skip are matched by slot number instead of target star. Two segments that share an end count as crossing when their bounding boxes overlap. | Lane check `0x40ab60`, crossing test `0x745170` | Ported as is | [galaxy-generation.md](reverse-engineering/galaxy-generation.md) |
| 11 | **Some rule cells are never read.** Cells missing from a table leave their value at 0, and rows or columns past a loop's bounds are skipped. Both happen in the shipped spreadsheets. `FLUModifiers` is never read at all. | Table loaders | Ported as is | [economy-tables.md](reverse-engineering/economy-tables.md), [forced-labour.md](reverse-engineering/forced-labour.md) |
| 12 | **The finance adviser can pour the rest of the budget into unrest.** In its second round it caps the unrest item at what the worse planets cost less what the item already has. When that is below what it has, the step is negative, and as an unsigned number it is "more than what is left", so the item takes all that is left. | Finance adviser `0x61e6d0`, the round loop | Ported as is in `moo3_sim::finance_ai` | [ai.md](reverse-engineering/ai.md), the finance adviser |
| 13 | **Infrastructure has no cap, and a government area at level 0 adds the most.** A region's infrastructure is compared with three times its base and the answer is dropped, so nothing caps it. Slot 5 takes the corruption level less one as unsigned, so a level under 1 reads the table's last row (`GovInfrastructure` row 4). | Region `0x6bd590`; government area slot 5 `0x66b730` (`JBE` at `0x66b85e`) | Ported as is in `moo3_sim::gov_areas` | [government-unrest-research.md](reverse-engineering/government-unrest-research.md), government areas |
| 14 | **A loaded single-player game loses its turn timer.** A new game keeps the START NEW GAME timer (ten minutes unless "no game turn limit" is ticked), but loading a game sets "no limit" unless it is a network game, whatever the game was started with. | Game load, `0x4bdbd1` (game `+0x12d0`) | Ported as is: LOAD GAME drops a single-player save's timer | [ui-layouts.md](reverse-engineering/ui-layouts.md), start new game |
| 15 | **Humanoid races win in silence.** `Music.txt` counts one victory track for the Humanoid family, but the install has no `Victory0_1.aif`, so a Human, Evon or Psilon win plays nothing. | Track names `0x4f25b0`, playback `0x4ad970` | Ported as is: the music stops | [music.md](reverse-engineering/music.md) |
| 16 | **Sentient planets and refugees never appear.** `Planetary Specials` draws `Sentient Planet` (class `SpSenPla`) and `RefugeeTable` lists `SpRefu` rows, but the special maker knows neither class, so they make nothing. No row jumps to `RefugeeTable` anyway. | Special maker `0x6c7c10`, class table `0x92d680` | Ported as is: those draws make nothing | [planet-specials.md](reverse-engineering/planet-specials.md) |
| 17 | **An abandoned colony is small slightly less often than its data says.** The size is rolled from 1 to the total and compared with "under `SmChance`", so a small colony comes 49 times in 100 instead of 50, and a large one 16 instead of 15. | `0x6c51f0` | Ported as is | [planet-specials.md](reverse-engineering/planet-specials.md) |
| 18 | **Random research adds nothing.** `RandomResearch` (`AddReseE+=10`) puts its research on the region's list, but research points read `AddReseE` only from the empire's own list. Its discovery reward does go on that list, but a task force finds it at the end of the turn and aging empties the list before research reads it. | Empire slots 77 (`0x673a20`) and 208 (`0x6774c0`) | Ported as is: the effect sits on the planet unread | [planet-specials.md](reverse-engineering/planet-specials.md) |
| 19 | **FLU generators skip any race that shares the empire's race number.** A generator gives no labourers to an empire of its own race, but it compares only the race's number within its species, so an empire whose race is the first of its species (Human, Meklar, Sakkra, Silicoid and others) gets none from any generator whose race is also first of its own species. | New labourers `0x683560` (empire slot `0x178`, `+0x81`) | Ported as is in `moo3_sim::labour` | [forced-labour.md](reverse-engineering/forced-labour.md) |
| 20 | **The Guardian's homeworlds all get the same climate, and the species number as their description.** `GuardianSpecials` names a species for each Guardian planet, but its loader writes that number where the description's string id goes, and the table the planet's climate is read from is never filled, so every Guardian planet gets species 0's ideal climate. | `GuardianSpecials` loader `0x6c7060` (`0x6c7a59`), `0x6c8710` (`0x960070`) | Ported as is in `moo3_sim::guardian` | [planet-specials.md](reverse-engineering/planet-specials.md) |
| 21 | **Each Guardian marks an artifact as held by no one.** Making a Guardian special picks an artifact nobody has and adds holder `0xff` to it without taking it, so that artifact is not freed again when the last empire holding it dies or an Antaran X special holding it is deleted. With no artifact left, the pick gives `0xff` and the holder is written past the five artifacts. | `tSpecGuardian` `0x6c5f80`, `0x464ac0` | Ported as is, except that with none left nothing is written | [planet-specials.md](reverse-engineering/planet-specials.md) |

## Fixed rather than kept

One original fault is corrected, because keeping it would only corrupt
the port's own records and would not change play:

* Off-road links (`0x410190`): pass 2 builds each link with the loop counter (the star count)
  as its start. The port records the right star
  ([galaxy-generation.md](reverse-engineering/galaxy-generation.md)).

## Dead code, not a fault

Code the game never runs is noted where it was found, and is not listed
above. For example, the second growth function `0x6b6aa0` is
unreachable ([population.md](reverse-engineering/population.md)).
