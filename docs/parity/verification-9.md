# Verification cut sheet, plan rows 9.2 on (discovery, Windows PC)

Plan: [`../plans/9-discovery.md`](../plans/9-discovery.md). Status of each row
lives in [`../project-plan.md`](../project-plan.md); this sheet holds the
evidence. Compared with main at `d0218be`, 2026-12-23.

Verdict key: **Covered** = port matches. **Gap** = differs. **N/A** = not a game
rule. **BLOCKED** = cannot be tested until a stated feature exists.

| Row | Area | Verdict | Result so far |
|---|---|---|---|
| new 9.62 | Loading an original save | Covered since | Each empire forgot the stars it had explored; fixed |
| new 9.63 | Computer fleets' routes | Covered since | They travelled off the lanes; fixed |
| new 9.64 | Loading an original save | Covered since | A breakaway empire was loaded as a person's; fixed |
| 9.2 | Blockades | Covered since | None in the port before; 80 of 101 now the same a turn later |
| 9.3 | Planet governor, build choices | Mostly covered since | Areas and most buildings within about 10% after 30 turns; still too many ships queued |
| 9.4 | Settling, scouting, defence | Mostly ported | 9.63 was the main cause; then the reserve, fill, passes and defence below |
| 9.6 | Peoples and migration | Mostly fixed | Over 70 single turns owned planets gain as many people as in the saves (1,576.0 units); planets nobody owns 1% fewer |
| 9.7 | Economy details | Partly checked | Only the building counts: 99.3% of planets the same after a turn |
| 9.10 | Reports never posted | Partly covered | Most of the row was done by PR 487; what is left is listed below |
| 9.11 | Spy risk | Covered since | Risk right for 5,544 of 5,571 pairs; it was 4,627, and 0 of the 944 above 0 |
| 9.35 | Power ranking | Covered since | From a save the power is exact for 738 of 744 empires; after one turn the place is right 548 of 655 times (it was 179) |
| 9.36 | Ships and task forces | Covered since | Old designs piled up; fixed, now within 1.5% of the original's a turn on. The row's other parts are in or needed nothing |
| 9.38 | Unread spreadsheets | Checked | No gap: 10 of the 14 file names are not in `moo3.exe`, and nothing in a game uses the other three the port does not read |

Not looked at yet: every other open row of section 9, and all of its Screen and
Assets rows, which need both games on the desktop.

## How it was measured

The original's autosaves of turns 30 to 100 of one game (`MOO3_RE\longrun`) are
loaded with `GameState::from_original`. Two measures:

* **One turn**: load turn T, play one turn with no orders, compare with the
  save of T+1. 70 pairs.
* **Long run**: load turn T, play 10 or 30 turns, compare the eight computer
  empires' totals with the save of that turn (30+10, 30+30, 60+30, 70+30).

The figures below were taken before 9.62 to 9.64 were fixed; the plan rows have
the figures after.

Limits: a long run rolls its own dice, so only differences well past chance
count here. The person in the save gave orders that the port does not get.
Exploration was put back by the probe before each run (see 9.62), or the
comparison would not be fair. The probes are scratch code outside the
repository: `MOO3_RE\disc9\probe`, results beside it.

## 9.62 Loading an original save loses exploration

The save's star field `+0x5c` holds, for each slot, 2 when the empire has
explored the star. `moo3-data` reads it (`Star::field_5c`);
`moo3_sim::original` does not use it. After loading, an empire knows only
stars where it holds or has something:

| Turn | Original, explored per computer empire | Port after loading |
|---|---|---|
| 30 | 9 to 17 | 2 to 5 |
| 100 | 24 to 58 | 4 to 13 |

Every comparison that plays on from an original save is affected, on both PCs.
Whether the known lanes and planet scan levels are lost too was not checked.

## 9.63 Computer fleets travel off the lanes

Task force turns on a leg between stars, computer empires:

| | On a lane | Off-road |
|---|---|---|
| Original, turns 30 to 100 | 3,344 | 0 |
| Port, 30 turns from turn 40, colony task forces | 298 | 746 |
| Port, the same, other task forces | 443 | 721 |
| Port, own new game (2 Arm Large, 8 computers), to turn 60 | 215 | 988 |

Cause, read in the exe: the route tree (`0x6d3c50`, `0x6d3520`) is called with
flags `0x1b` or `0x19`. Its step `0x6d2e70` asks each link's slot 15 (1 for an
off-road link) and skips the link when flag 8 is set; both values have it. The
tree adds up travel cost, not links. The port's `settling::links` chains
`galaxy.offroad` to the lanes and `settling::route` takes the fewest links.

An off-road leg costs 20 times a lane's, so a colony ship takes 40 to 95 turns
for one. From turn 40 to 70 the original sent 48 colony task forces and 39
arrived or ended, in 5.8 turns on average; the port sent 97 and 22 ended.

`links` has other readers (`ai.rs`, `military_ai.rs`, `local_defence.rs`,
`travel::path`). A person's own route may go off-road in the original, so check
each caller's flags before changing them all.

## 9.64 A breakaway empire is loaded as a person's

"Neea" breaks away on turn 67 in slot 11. `original.rs` takes every slot from 1
to 15 for a person, so from turn 67 the loaded game has two people and nobody
plays Neea. A breakaway takes the lowest free slot and its player type is set
to a computer ([`breakaway.md`](../reverse-engineering/breakaway.md)). Whether
the save keeps the player type was not checked.

## 9.2 Blockades

The rule is in [`economy-turn.md`](../reverse-engineering/economy-turn.md),
"Blockades". The first reading here was wrong in two places: the mark is
cleared after every turn's orders, so it needs a battle each turn, and a draw
blockades only when the missions called the battle off.

* **In the saves** (system `+0x8c`): from turn 38, 1 to 5 systems at a time.
* **In the port**, each save of the long game played one turn and set against
  the next (probe `blkturn`): 80 blockades in both, 21 only in the save, 25 only in
  the port. 66 of the 80 were there the turn before. Eight of the 21 are of an
  empire with no planet at the star.
* `autosave_compare` over the same turns: gross product 82 to 84 of 654
  exact, taxes 99 to 100, treasury 44 to 46.

## 9.3 Planet governor and build choices

Long runs, port against original, computer empires together:

| Figure | 30+10 | 30+30 | 60+30 | 70+30 |
|---|---|---|---|---|
| Research areas | 28/46 | 28/96 | 93/162 | 108/208 |
| `HydroFrm` built | 19/42 | 19/126 | 108/207 | 123/239 |
| Ships queued | | 181/84 | 282/127 | 333/151 |
| Ships | | 317/247 | 740/570 | 908/764 |

* `HydroFrm` is known and has room, yet the port builds none in 30 turns (it
  loses a few). `AdvRsrch` goes from 10 to 11 where the original goes to 128.
  `MatConMd`, `AstroUni` and `MoblCent` reach 0.1 to 0.5 of the original's.
* Research points are 0.82 to 0.95 of the original's; the treasury 0.66 to
  0.85; after 30 turns maintenance is 1.6 to 1.8 times.
* Recreation and military areas come out about double from turn 60.
* Colonies, population and total areas are within about 13%.

**Since ported.** The cause was the goals: the port started them all at 0,
where the original starts each modifier at its `Modifiers.txt` priority, and
never scored research, rich and lush regions, room for people, gravity,
infrastructure and others. After 30 turns, before and after, against the
original:

| Figure | 30+30 | 70+30 |
|---|---|---|
| Research areas | 28, now 107 / 96 | 108, now 223 / 210 |
| Government areas | 35, now 61 / 59 | 88, now 117 / 108 |
| Industry areas | 226, now 193 / 188 | 547, now 466 / 446 |
| Mines | 374, now 291 / 275 | 639, now 544 / 510 |
| `HydroFrm` | 19, now 85 / 126 | 127, now 208 / 242 |
| `AdvRsrch` | | 11, now 98 / 129 |
| `AstroUni` | 0, now 7 / 5 | 21, now 61 / 59 |
| `SanInfra` | | 0, now 212 / 213 |
| Research points | 0.70, now 1.12 | 0.90, now 1.01 |
| Maintenance | 1.41, now 1.26 | 1.19, now 1.30 |

**Ships queued, since ported too.** Every colony took the empire's largest
hull; the original limits each to 4 plus its shipyard modules and has it
order a module in place of a ship too large. In the original's saves 1,417
of 1,449 queued ships fit that limit. Before and after:

| Figure | 30+30 | 70+30 |
|---|---|---|
| Ships in the queues | 205, now 105 / 84 | 354, now 226 / 155 |
| `BscSysMd` built | 33, now 49 / 48 | 79, now 110 / 116 |
| `SWLEMMod` built | 16, now 36 / 35 | 66, now 91 / 92 |
| `MatConMd` built | 0, now 3 / 2 | 22, now 65 / 66 |
| Maintenance | 1.26, now 1.22 | 1.30, now 1.12 |

**Which ships, since ported (9.4).** What one turn adds to the computers'
military queues, from each save of turns 30 to 59 and 70 to 99:

| Item | 30 to 59 | 70 to 99 |
|---|---|---|
| Colony ships (mission 8) | 214, now 32 / 43 | 361, now 108 / 96 |
| Transports (7) | 70, now 22 / 19 | 206, now 49 / 43 |
| Mission 1 warships | 1, now 42 / 50 | 59, now 93 / 126 |
| Mission 3 warships | 43, now 22 / 24 | 134, now 21 / 18 |
| All items | 820, now 607 / 625 | 1,995, now 1,310 / 1,357 |

The causes: the category draw is not squared; items go to the colonies
cheapest first; colonies in the poorer half take only what their queue's
money pays for; ships and troops already queued, free transports and
queued ones count; system ships and orbitals do not. After 70+30: ships
705 / 766, by mission 0.74 to 1.00, ships queued 153 / 155, the troop pool
458 / 469 (it was half).

**The other draws.** The original's weighted lists count squares only when
their byte `+0x28` is set; several set it and clear it at once. All 49
functions that draw were read: the port squared by mistake in the ship
categories, garrisons, attack targets, the New Orions' strike, system
defence ships, spies (talents, skills, missions, blame) and where migrants
go (which also keeps only entries of a fifth of the largest).

**Local defence** (2026-12-24). Items the computers added over single
turns from the original's saves of turns 70 to 99, original / port:

| | Original | Before | Now |
|---|---|---|---|
| Planetary shields | 13 | 3 | 19 |
| Missile bases | 13 | 27 | 12 |
| Beam bases | 47 | 38 | 48 |
| Space bases | 61 | 55 | 71 |
| Orbital ships | 26 | 10 | 25 |
| System warships | 100 | 66 | 94 |
| Deployment centres | 25 | 20 | 22 |

Three causes: the choice of the building (original bug 161), the
threatened stars ([`ai.md`](../reverse-engineering/ai.md), "Border and
threatened stars"), and which colonies count as the least defended fifth
(the newest, not those with the highest star numbers).

**Whom computers attack.** Only systems on the enemy's own list of
threatened stars (`0x631e10`); all 53 attacks the original started in
turns 50 to 99 are. The port took any system. It now starts 60 in the same
single turns.

**Research goals (2026-12-24).** The governors' requests to research were
missing, so a computer empire never had a research goal in the port. Over 132
draws (14 saves, one turn on) the original has none in 85, factory efficiency in
27 and other tags in 20; the port now has 82, 38 and 12. A ticket in the draw
was also twice as heavy for empires that know any technology; in the original
that is for holders of an Antaran artifact. Rule:
[`planet-governor.md`](../reverse-engineering/planet-governor.md), "Asking for
research".

## 9.4 Settling, scouting and defence

Colony task forces under way 61/12, 67/21 and 87/25 (30+30, 60+30, 70+30); all
task forces 116/68, 206/81, 226/89; idle ones 70/18, 82/21, 104/25; on attack
duty 11/3, 51/8, 54/17. Fix 9.63 first and measure again: ships that never
arrive explain part of it. After the fix (30+30, colony task forces not counted
again): task forces 89/68, idle 39/18, attack duty 9/3, maintenance 1.25 times.
After the ship orders above (70+30): settling 23/25, all task forces 180/90 with
nearly as many ships in them (235/250), so the port's are half as large.

**Since ported.** The causes: free ships were kept at a star where the
original has one reserve for the whole empire; task forces were not filled to
their size's most ships; scouts and colony ships did not come from the reserve;
ways led on through other empires' systems; the Guardian, the expeditions under
way and the artifacts were not read from a save; defence held ships back; and
attacks did not go first for systems shared with the enemy.
New task forces, the port played one turn from each save of turns 70 to 99:

| New task forces | Before | Now | Original |
|---|---|---|---|
| Colony | 65 | 65 | 53 |
| Scouts | 133 | 39 | 36 |
| Defence, one ship | 90 | 15 | 12 |
| Defence, larger | 7 | 11 | 9 |
| Attack and transports | not counted | 42 | 34 |
| Expeditions | about 130 | 9 | 12 |

Defence forms on the same 12 turns, for the same empires, as the original, and
for the same system all but once (one more system on turn 94). An earlier count of
the original's left out task forces with a name already in use, so its figures
(21 colony forces, 17 scouts, 9 defence) were too low.

**Attacks, 2026-12-24.** New task forces on attack duty over the same 30 single
turns: the original 34 with 184 ships, the port 41 with 257 before and 35 with
232 now. All 18 of the original's troop transports are now sent on the same turn,
to the same star, with as many ships and units. Three causes: the troops wanted
were short by the units aboard transports on their way, not by their room; ships
still regrouping were counted as able to carry; and stars never explored were left
out though their owner was met. The warships' targets, missions and sizes are
drawn, so they differ.

After 70+30, with the expeditions now read counted on both sides: task forces
124/112, ships in them 318/337, ships in the reserve
451/516, on defence duty 31/26, on attack duty 27/17, settling 27/25, scouts
21/22, colonies 150/157.

## 9.10 Reports

The person's situation report, 70 single turns, port / original / same kind
and count:

* **Covered**: tech projects (available 54/54, visible 58/56, complete 38/36,
  prototype 33/33, positive overrun 12/12), `SpecialDiscovered` 19/19,
  `SpyBuilt` 14/14, `ConstructionComplete` 255/286 and
  `MiltConstructionComplete` 99/133 (the person's own orders are missing).
* **Gap, in the saves and not named in the port**: `CitizenFearT` 13 (a scandal;
  [`spies.md`](../reverse-engineering/spies.md) says it posts nothing, the
  saves show it does), `TaskForceDisband` 4, `EntourageLeader` 3,
  `TechOverrunRaceUnknown` 3, `LeaderDied` 1.
* **Not seen in these saves, and not named in the port**: `TaskForceFormed`,
  `GroundForceFormed`, `GroundForceDisband`, `ColonyTFChristened`,
  `OutpostTFChristened`, `ColonyTFDisbanded`.
* `SpyInsertSuccess` (0/8) is a person's order, so this test cannot reach it.
* `ExpEntireSystem` (29/14) and `FirstContact` (4/2) are not gaps on this
  evidence: the probe did not put back the person's explored stars.

## 9.11 Spy risk

After one turn, of 5,571 pairs of empires the port's risk is right 4,627 times,
always where it is 0. In the other 944 the original has 1 to 3 (920 are 3) and
the port 0. The edge matches in all 5,571.

`0x689810` read again: the missing ranking term is the difference of the two
empires' power over 3, added when mine is the better or equal place and taken
away when it is worse. Power is large, so in practice risk is 3 for a met
empire ranked level or below, else 0. In 939 of the 944 my place was level or
better. The risk sets a placed spy's upkeep and his chances. The term needs
the right power, so 9.35 goes with it.

**Since ported**, with the border policy term. After one turn 5,544 of 5,571
risks are right. The other 27 are pairs whose places changed because the
port's own power was a little off.

The effects on the ground unit pool are no gap: `SpyMissions` uses only
`EvGrRDly` of them, ported in pass 140 (`0x67bce0`). No table names the
classes behind `0x67bba0`, `0x67bd70` and `0x67be80`.

## 9.35 Power ranking

After one turn, 655 empires: place right 179 times, power within 10% 118 times.
Most are low, 0.3 to 0.9 of the original's, and some more than double. The
missing terms are in
[`random-events.md`](../reverse-engineering/random-events.md) "Power". New: the
field level kept beside it (`+0x128`) is 1 or 2 too low in 607 of 655, 44 are
right.

**Since ported.** Worked out from the saves themselves, the power is exact for
738 of 744 empires, and the place and field level for all 744. After one turn
the place is right 548 of 655 times, the power within 1% 363 times and within
10% 600 times, and the field level 637 times. What is left comes from the
turn's own differences (people, planets, money), not from the formula.

## 9.6 and 9.7 One turn, planet by planet

Of 12,415 inhabited regions: the same people in 10,915; the port has people
where the original has none in 888, and none where it has some in 585; another
species in 27. Population is within 1% in 7,859 and more than 10% off in 2,072
of the 11,701 that have people in the original. Which part is migration, landings or
growth was not split. Buildings on the planet: the same count on 40,003 of
40,296 planets.

### 9.6 after the fixes

Seventy single turns, saves 30 to 100, change of people in units:

| Planets | Port before | Port now | Original |
|---|---|---|---|
| Owned | 1,548 | 1,576.0 | 1,576.0 |
| Nobody's | 290.5 | 246.5 | 248.6 |

Causes: the Residential Metroplex, Mass Vertical Urbanization and the four
ecology buildings did nothing; an abandoned planet's people never starved;
computers called people to footholds in systems where they own nothing;
migrants went to planets just struck. Empty planets settled only in the port
fell from 194 to 147 planet-turns (the original settles 106, 38 of them by
no empire). The largest left was one planet, star 15 orbit 5, on 34
turns: the port's computer landed a colony ship there each turn. That was not
migration but row 9.72's planet choice, and is fixed too (124 planet-turns now).

### 9.72 The list of planets to settle

In 71 saves each computer's list (`tColonyRequest`, military `+0x1d0`) holds
exactly the planets the port calls open: 49,059 entries, none missing on either
side. Of them 1,226 are marked taken (state 2); on 449 of those no ship is on
the way any more. Those are planets a system colony ship was sent to, and no
other ship follows. A task force frees its planet when it lands (`0x49aef0`),
and another may be sent (14 times in these saves).

## 9.36 Designs

Computer empires' designs: 802/494, 906/655, 1,073/789 (30+30, 60+30, 70+30).
The original drops unused ones after a redesign.

Ported. Played one turn on from a save, the computers' designs are now, port
and original: 473/474 (turn 33), 544/549 (49), 646/655 (65), 779/784 (81),
913/920 (97). Before the redesign clears a queue, a few more ships of outdated
designs wait in the port's queues (5/3, 15/14, 23/23, 16/14, 37/34).

## 9.38 Spreadsheets no code reads

Searched `moo3.exe` for each name. Found as file names: `IntelligenceSpending`,
`LeaderBonus`, `Moo3Sounds`, `PlanetImages`. The port reads `Moo3Sounds` only.
Not found as file names: `IntelligenceParameters`, `Disinformation`,
`MoleNames`, `CollateralDamage`, `Roadblocks`, `Effects`, `PlanetLabels`,
`shipVisualInfo`, `StmtInput`, `CheatCodes`. Those are probably unused by the
original too, unless a name is put together while it runs.

The three the original loads and the port does not:

* `IntelligenceSpending` (`tFunnelTables`, `0x688d00`): what a point of
  disinformation or covert operations costs. Only screens turn money into those
  points ([`spies.md`](../reverse-engineering/spies.md), pass 139).
* `LeaderBonus` (`0x691710`): four tables. `LeaderStats` (`0x95d660`) and
  `LeaderStatMults` (`0x95e7e8`) are named nowhere but in the loader and in the
  code that makes and frees them. `StyleChangeUp` and `StyleChangeDown` are read
  by `0x6919b0`, which only leader slot 36 (`0x68ef60`, a change of luck) calls.
  No caller of that slot was found; a leader ages through slot 27, which leaves
  the style alone.
* `PlanetImages` (`0x58c890`): test pictures ("TestSurface1") for the
  developers' planet test (`tGameStatePlanetTest`). Making a game loads them
  into `0x9c0008` too, but only the loader looks anything up there.

"No caller found" is from reading the disassembly for the table's address and
the slot's offset; a call through a computed address would not show.

## 9.42 Unclassified functions

`tools/re/link_functions.py` climbs from each function to the first classed code
that reaches it. All 2,267 link up; the list is
[`function-links.tsv`](function-links.tsv) (`linked` "beside" means nothing
reaches it, so the areas are its neighbours' in the exe).

| Used by | Functions | KB |
|---|---:|---:|
| Screens, files and the network only | 945 | 174 |
| Those and rule areas | 745 | 119 |
| Rule areas only | 577 | 100 |

The 784 that touch the game's state or serve only rule areas were read in part,
and in full where they looked like rules; the other 1,483 were skimmed. Nearly all
are lists, trees, sorting, texts, windows and order messages. The rules among them
are ported:

* `0x6a07b0`, `0x6a0ba0`: a planet's pollution, before and after building.
* `0x6cd7b0`: a new spy's training time with `SpyTime`.
* `0x6a3530`: does a planet lie within the harvest ring (`BioHRing`)?
* `0x699060`: buildings that no longer have a place go.
* `0x677bd0`: a share in thousandths of the money there is.
* `0x549ac0` to `0x54a300`: a task force's nine other ways to choose a target
  (nearest, weakest and so on). The original always takes the first way
  (`0x546dbc`), so they never run.
