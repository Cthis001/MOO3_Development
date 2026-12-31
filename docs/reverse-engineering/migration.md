# Migration: people moving between regions and planets (plan item 5.9)

These notes come from reading the decompiler output and disassembly of
the GOG `moo3.exe`, and from comparing consecutive autosaves of one game.
No decompiled code is copied here. All arithmetic is in the game's 48.16
fixed-point type. The port is in `moo3_sim::migration`, and the tables
are in `moo3_data::rules::migration`.

Two steps of the turn move people. Both come after the planets have
grown:

1. **The growth spill** (`0x6b6180`): a region's growth for the turn can
   leave for another region of its planet. This is how a new colony
   spreads over its planet.
2. **Migration** (`0x6b6260`, "PushPull Migration"): a share of a
   region's people leaves for a planet, or a region, that pulls them.

## Where they sit in the turn

The ageing step (`0x4ac190`) runs in this order:

1. Each empire empties its own planets' modifier lists (empire slot 49).
2. Events (`0x6baba0`), then the lists are filled again (`0x4ac140`).
3. Each empire's economy (slot 44). Colony ships land after the planets'
   turn (`tSector` slot 44).
4. The treasury (slot 77).
5. Every star's turn (`0x403a10`, star slot 62, `0x6d4bf0`): each
   planet's specials tick and growth (planet slot 358), then **the growth
   spill**, then task forces explore. People they find migrate and settle
   their planet in step 6 of the same turn (in the port since network
   protocol 135).
6. **Migration** (`0x6b6260`), then every star's slot 63 (`0x403a50`,
   `0x6d4df0`): its planets' **ownership check** (slot 360, `0x69c8b0`).
7. Diplomacy and the rest.
8. The local player's empire (slot 223, `0x67cab0`) posts
   `TargetedMigration` for each of its migration targets that took
   immigrants this turn.

Two things follow, and both show in the saves:

- **Growth reads this turn's food.** It runs after the economy, so the
  food shares come from the ledger the economy has just written.
- **A colony grows on the turn it lands.** The settlers land in step 3
  and grow in step 5. The planet's lists were filled in step 2, when
  nobody owned it, so for that one turn it still has an unowned planet's
  lists: every special counts twice
  ([`original-bugs.md`](../original-bugs.md), row 35) and the region's
  limit is not scaled by its ecosystem
  ([`population.md`](population.md)).

The port had growth before the economy and a new colony growing a turn
late. Since pass 164 `GameState::age_galaxy` follows the order above:
economy, landing, growth, the spill, migration. The ownership check stood
before the spill until 2026-12-24 (plan `original-save-tests.md`).

## Tables

`0x6b8840` loads `Population.txt`. The tables these steps read:

| Table | Shape | Used for |
|---|---|---|
| `StayPercentage` | 21 species | The spill's roll |
| `PopulationGrowthPlanet` | 8 classes × `NaturalLimit`, `Overcrowding`, `MaxPop` | The spill's weight for a region with room |
| `PopGrowth` | 11 levels × `Jobs Multiplier`, `Fertility Multiplier` | The same weight's scale |
| `PopulationMoving` | 7 rows of `PctFull`, `Eligible` | The share of a region that may migrate |
| `PopMisc` | 5 rows × 2 | Row 3, `PopDensity`: the natural and overcrowded shares of the limit. Row 4, `Immigration`: the least a planet takes a turn, and how many times its growth it takes |
| `PushFactor` | 5 | The push score |
| `PushPullPlanet` | 12 | The planet pull |
| `PushPullRegion` | 13 | The region pull |

`PopGrowth` is read as whole numbers with every digit there is, so `1.41` is
141 and the `2` two columns on is 2. In the running game's memory the jobs
multipliers of levels 0 to 10 are 1, 141, 173, 2, 224, 245, 265, 283, 3, 316,
332 and the fertility multipliers 1, 1, 117, 135, 155, 176, 2, 227, 259, 3, 1.
So people spill to a region of fertility 2 to 5, 7 or 8 a hundred times more
readily than to a better one at 6 or 9
([`original-bugs.md`](../original-bugs.md), row 227). The port cut the
fractions until protocol 132.

## The growth spill

For each star, `0x6b6340` makes two passes over every region of every
planet.

**Pass 1** asks each region how much leaves (`0x6b68d0`). Nothing leaves
a region whose owner has no empire. Otherwise:

- **Growth above 0.02** (a constant in the exe): roll 0 to 99. The whole
  of the turn's growth leaves when the roll is above
  `StayPercentage[species]` plus the `GrowPush` modifier sum.
- **Growth of 0.02 or less**: no roll. With `P = trunc(pop × 10)` and
  `N = trunc(trunc(limit × 1000) × 0.0075)` (also a constant), the
  amount is `(P − N) / 10` when `N < P`, which is the people above about
  three quarters of the limit. An empty region is asked its limit here too, for
  no species, and keeps the answer until the next turn starts, also for people who
  move in with pass 2 ([`population.md`](population.md), "What an empty region remembers").

**Pass 2** places each lot. The planet's `mImmgrat` product must not be
0. Every other region of the planet is weighed (`0x6b6aa0`), the weight
is multiplied by that product and truncated, and one region is drawn in
proportion to its weight, walking the regions first to last. The source
loses the lot; the destination takes the migrants' species and race and
gains the lot.

**The weight** (`0x6b6aa0`) is kept per region per turn for one species.
A region that holds another people weighs 0.

1. `cap` is the region's limit for the migrants' species under the
   region's owner. `gap = cap − pop × 100`. When the gap is not
   positive the count `n` stays 0. Otherwise
   `n = trunc(gap × 1000) × MaxPop[class]`.
2. Inside step 1, if `cap − 0.9 × cap` is positive, add
   `trunc(Overcrowding[class] × that × 1000)`.
3. Inside step 2, if `cap − 0.75 × cap` is positive, add
   `trunc(NaturalLimit[class] × that × 1000)`.
4. The weight is `round(n × (FertilityMultiplier[fertility level] ×
   the owner's FertMult product + JobsMultiplier[trunc(region's jobs)] ×
   the owner's JobsMult product))`, and at least 0.

Step 1 compares the limit with a hundred times the people, so only a
region holding under a hundredth of its limit draws anyone: in practice
an empty one. Steps 2 and 3 do not read the region's people at all
([`original-bugs.md`](../original-bugs.md), row 37). The jobs index has
no upper bound either (row 38).

Earlier notes called `0x6b6aa0` dead code. It is not: the decompiler
loses the caller's second pass, and the disassembly shows the call.

## Migration

`0x6b7000` walks every empire, and `0x6b7100` every system the empire
has. For each it first works out how far the empire's people can travel
from that star (below), then asks every region the empire owns there.

### Who leaves, and how many (`0x6b7270`)

A region needs people and an owner. Its **push score** (`0x6b73d0`):

- Unrest state 1 to 3 adds `PushFactor[2] × state`. State 4 adds
  `PushFactor[3]`. In state 5 the score is 0 and nobody leaves.
- Crowding, with `P = trunc(pop × 10)` and `L = trunc(limit × 1000)`:
  above the natural line `trunc(L × 0.75 / 100)` each tenth adds
  `PushFactor[1]`, and above the overcrowded line `trunc(L × 0.9 / 100)`
  each tenth adds `PushFactor[0]` as well.
- When the score is not 0, or the region has more people than jobs, and
  the planet is not one of its owner's migration targets, add
  `PushFactor[4] ×` the number of targets the empire has.

One roll from 1 to 100 follows; the region migrates when its score is
above the roll. The share that goes is `Eligible` from the first
`PopulationMoving` row whose `PctFull` is not below `pop / limit` (the
last row when none is), times the region's people.

### Where they go (`0x6b76b0`)

The lot travels between planets when the region's `mEmigrat` product is
not 0. It is then cut into `round(amount)` equal parts when it is above
one unit; otherwise it moves in one piece.

For each part:

1. Between planets: every planet, whoever owns it, at every star the
   walk reached, with a planet pull above 0, is a candidate. One is
   drawn by weight, then a region on it; a planet with no region to
   offer is dropped and another drawn. Within the planet: a region of
   the same planet is drawn.
2. The planet takes no more than `max(growth × Immigration[1] −
   immigrants, Immigration[0] − immigrants, 0)` this turn.
3. The source loses what moved. An empty destination region takes the
   migrants' owner, species and race.
4. Between planets, the source colony's emigrants and the destination
   colony's immigrants go up by what moved.
5. What is left to place goes down by the **part**, not by what moved
   ([`original-bugs.md`](../original-bugs.md), row 39). Below a quarter
   of a part, the rest is dropped.

Both draws go through `0x6b7610`: a weighted list of `0x420090(1)`, whose
"squared" byte is clear, so each entry counts with its weight as it is;
only those of at least a fifth of the largest weight (rounded up) take
part. (`0x4201c0`'s mode 2 only says that equal keys are not merged; it
is the byte at `+0x28` that makes the draw count squares.)

A region's people below 0.0008 are gone (`0x6be030`), and the region
forgets its species.

### The planet pull (`0x6b7b50`)

The sum of `PushPullPlanet` rows, times the truncated `mImmgrat` product
of the planet:

| Row | Applies |
|---|---|
| 0 | per jump from the source star |
| 1, 2, 3 | the planet's class for the migrants: 0 to 3, 4 or 5, 6 or 7 |
| 4 | per region holding the migrants' species |
| 5 | per region holding the migrants' own race |
| 7 | per unit of the planet's limit for the migrants |
| 8 | the planet is a migration target of the migrants' empire |
| 9, 10, 11 | gravity efficiency in eighths: 7 or more, 6, 5 or less |

The pull is −999 when the planet was struck in the last few turns or is
destroyed (body slot 8, planet `+0x78`: the countdown a bombardment sets,
−1 when destroyed; plan 9.6; it stands still while nobody owns the planet), when it has already taken more than both arrival limits, or when it has people and
no region that is empty or holds the migrants' own people. A sum below
−500 after the jumps ends the count early.

### The region pull (`0x6b7fb0`)

The sum of `PushPullRegion` rows:

| Row | Applies |
|---|---|
| 0 | the region holds another people |
| 2 | its people are starving |
| 3, 4 | unrest state 1 to 3; 4 or 5 |
| 5 | per unit of jobs above people, rounded |
| 7 | per tenth below 0.75 of the limit |
| 8 | per tenth above 0.75 of the limit |
| 9 | per tenth above 0.9 of the limit |

Rows 0 to 4 and 9 count only where the region has people. The limit is
asked for the region's own species, so an empty region has neither a
lifestyle bonus nor a class multiplier. Rows 11 and 12 multiply a star
figure and a colony figure that are 0 as shipped.

### How far they travel (`0x6b85b0`)

A breadth-first walk from the region's star over the star lanes gives
each star its number of jumps. The walk starts only where the empire
has a system that is not blockaded. It follows a lane the empire knows
that is not off-road, to a star the empire has explored and has not
visited yet in the walk. A star's list (`+0x48`) holds its wormhole beside
its lanes, and only off-road links are skipped (slot 15), so migrants go
through wormholes too. It passes through a star where the empire has
an unblockaded system, or where nobody has a presence and no other
empire's task force waits.

"Has a system" means the empire's own system object at the star (star slot
29, `0x6d7920`), and "a presence" the number of such objects (slot 27,
`0x6d78e0`). An empire can keep one at a star where it has no planet left.
Its own such system lets its people through; another empire's closes the way.

Three faults, kept ([`original-bugs.md`](../original-bugs.md), rows 40
to 42): the empire in slot 0 does no walk at all, star 0 is never
reached, and the table has 256 entries.

### Migration targets

A planet has a bit mask of the empires that made it a migration target
(`+0x160`). Order `0x24` sets or clears an empire's bit (planet slots
141 to 143), and the empire keeps a list of its targets
(`+0x2fc..0x304`). In the autosaves each computer empire's target is its
homeworld at first and its newest colony later.

## What the port does

`moo3_sim::migration` has both steps: `spill` and `migrate`, with
`push_score`, `eligible`, `arrival_cap`, `targeted` and `jumps` public
for tests. `Planet::migration_targets` is the mask, hashed only when
set, and comes in from original saves. `GameState::move_people` runs
both steps and posts `TargetedMigration` to every empire, not only the
local player, with the planet and `round(people × 1000)`.

The spill draws from stream `ECONOMY, 6` with the star's id and
migration from `ECONOMY, 7`.

Left out, each said in the code:

- **Blockades** stop the walk as in the original (plan 9.2, `economy-turn.md`).
- **`PushPullRegion` rows 11 and 12**, 0 as shipped.

**What loose regions send (9.72).** An empire can hold regions on a planet
nobody owns (pass 179, below). Those regions spill and push their people
too: `0x6b68d0` asks for the region's own empire, and `0x6b7100` runs the
empire's loose regions after its planets in each system. The port does the
same.

The planet's limit (slot 171) adds up what each region holds of its own
people, or of the planet's main people where it is empty (corrected in
pass 166; pass 165 took the first region's people for all).

`Command::SetMigrationTarget` is order `0x24`, `migration::crowding`
the two fill figures, `governor_target` the computer's choice (issued
from `ai::orders` with the planet governors) and
`GameState::drop_full_targets` the ownership check's part. In the client
a right click on a planet of yours on the star system screen, or its SET
MIGRATION button as in the original, sets or cancels the mark, and the name of a marked planet adds `Migration`.

## Migration targets

An empire's marks are bits in the planet's mask (planet `+0x160`, read
by slot 143, `0x693a10`, and written by slot 142, `0x6939e0`), with a
list of planets on the empire beside it (`+0x2fc`).

**The order** (`0x24`, 36, in `0x674c30`) carries a planet and a flag.
When the flag differs from the empire's bit, the bit and the list change.
Nothing checks who owns the planet. The case then runs on into order
`0x43`'s code, which looks the planet up in the player's list of colony
targets and, if it is there, rewrites its weight from this order's
value. The port has no such list.

**Who may be asked for one** (planet slot 144, `0x693a30`): the empire's
own planet whose average fill is under 0.75, or a planet nobody owns
where the empire holds a region. The average is over all the planet's
regions, each with its people over its own limit (`0x698d70` and
`0x6be100`, figure 9). The button (`SetMigrB`, `0x58ad41`, with the texts
`SYSMIGRT` and `SYSCNMIG`) does nothing on any other planet, so a mark
can only be taken back while the planet is still under the line.

**Computer players** (player type 3):

- A system's AI (`tAISystem` slot 18, `0x65ca10`) marks the planets that
  pass that check in the system's list `+0x70`, beside its list of owned
  planets at `+0xc`. It was first read as every planet of the system.
  The saves rule that out for owned planets: two homeworlds under the
  line stay unmarked. The list is the regions the empire holds on planets
  nobody owns (system slot 81, `0x6da020`, takes a region off it), and
  such a planet passes the check. So a computer player calls more people
  to every planet where it has a foothold, in a system where it owns a
  planet: no other system has this AI, and in 71 autosaves no foothold
  elsewhere is marked (plan 9.6). Ported in pass 180 (`ai::mark_held`).
- The planet's governor (`0x644c70`), on a planet with people: without a
  mark, it sets one when the planet has more jobs than people, or people
  under a quarter of its limit. With a mark, it takes it off when there
  are fewer jobs than people and people are over a quarter of the limit.

**Marks are dropped**

- at the ownership check (`0x69c8b0`), after migration: an owned planet
  whose average fill is over 0.75 loses every empire's mark; an unowned
  planet that gains an owner keeps only the new owner's;
- when a planet leaves its owner (`0x6a2c40`) for any reason but its
  people dying out.

## Checked against the saves

Five autosaves of one game, a turn apart:

- After one turn played from each save, every computer-owned planet has
  the target marks of the next save (48 planets over four turns, with
  marks set and dropped among them). The test
  `saved_migration_targets_follow_the_governors` repeats this.
- Two colonies land in the same region in the port as in the save. Each
  has exactly the save's people after the turn, which fixes the landing
  turn's growth and its lists. The test
  `saved_colonies_grow_on_the_turn_they_land` repeats this on whatever
  saves the install has.
- Where the port and the save both move people, the lots are the same
  size: the spill is the region's whole growth, and a region sends the
  `PopulationMoving` share of its people to its empire's target.
- Which turn a region rolls to send, and which region takes a spill,
  differ: the port does not have the original's random numbers.

## People when a planet changes hands (pass 178)

Every region keeps its people's species and race (`+0x18`, `+0x19`).
Neither the step that takes a planet from its owner (`0x6a2c40`) nor the
one that gives a region a new owner (`0x6bca90`) writes them. So the
people of a planet that is conquered, breaks away or is left behind stay
who they were: they work, eat, grow, fight as militia and judge their
government as their own race.

The race number is an empire's own. Empires get one each as the game
starts (`0x6c9410`), and empire `+0x80` and `+0x81` hold the species and
that number. In the autosaves every region an empire owns has exactly
those two bytes.

**Ported.** The port names a region's people only when they are not the
planet owner's own (`Region::people`), so `migration::rename` changes the
names whenever a planet changes hands: conquest, a break-away, a planet
left behind, and the first owner of a planet with people on it. Before,
a conquered people turned into the conqueror's. Saves bring other
empires' people in, on planets with an owner or without.

Since protocol 45 the port gives each starting empire a number of its own too
(`homeworld::Peoples`), so two empires of one race are two peoples: a planet one
takes from the other keeps its people as strangers. An empire that broke away
shares its people's number (`Empire::kin`). Older saves play on by the race
table's number (`PastRules::peoples_by_race`).

**Seen in the saves.** The last autosave has an empire's people on a planet
nobody owns yet: the next section.

## Who gets a new colony (pass 179)

Each region has an owner of its own (`+8`), also on a planet nobody owns.
Migrants who settle there hold their region for their empire. The planet
itself waits for the ownership check (`0x69c8b0`), which runs once
everyone has migrated (star slot 63). So a planet that a whole unit of
migrants reaches changes hands the same turn, and no save has an unowned
planet with that many of an empire's people.

For an unowned planet with one unit of people or more:

1. Each empire's regions there are added up. Natives are nobody's and do
   not count.
2. An empire with less than one unit is out.
3. The one with the most people takes the planet, compared in whole
   hundredths (the low 16 bits). Of two that are level, the one whose
   region comes first wins.
4. It takes every region (`0x693c90`), keeps its own migration target mark
   on the planet and drops the others', and is told (`NewColony`).

A planet lost for want of people leaves its regions with their old empire,
which gets it back if they grow to one unit.

**Ported** as `Region::holder`, `migration::claimant` and
`GameState::revolts`; saves bring the holders in. Before, the port gave
the planet at once to whoever arrived first, with however few people.

Splinter colonies still give the planet as they land, which is the same turn as
the check. (Colony ships did too until plan row 9.72; now they only put their
people down.) The port does not weigh them against
another empire's people who are already there.

## The order systems send in (QA 144)

`0x6b7000` takes the empires in slot order and asks each for its systems
(empire slot 182, `0x6763d0`, then `0x6b50d0`): the empire's own list, in the
order it gained them. `0x6b7100` takes each system's planets in that system's
list order too (`0x6b715a`, slot 52, `0x6b5080`).

It matters because a planet takes only `max(5 x growth, 0.05)` people a turn.
The oldest systems send first and fill the best planets; the lots of a new
colony draw the same planets, find them full and stay home (the piece is lost,
[`original-bugs.md`](../original-bugs.md), row 39). The port went through the
stars by number until 2026-12-25, so a new colony at a low-numbered star sent
before the homeworld. In the KLACKON game of turn 200 Drakka is star 10, fifth
in the empire's list and second by number, after Solocka.

`migration::walk_order` gives the order, from `Empire::systems` and
`GameState::planet_order`.

## Whether migrants come to a new colony (QA 135, 144)

QA saw Drakka I grow from 1068 to 1739 people in three turns in the port, and
from 1067 to 1134 in the original. Growth is the same in both, about 2 percent
a turn; the rest is people arriving. With one region settled the
colony's pull is 163 to 228, and the draw leaves out whatever is under a fifth
of the best planet's, about 166 here. So most games send nobody, and one early
arrival, which settles another region and adds about 80, brings more.

These figures are from before the order above was corrected:

* 32 games of the port from the turn 200 save, with other dice: nobody comes by
  turn 205 in 20 of them (1068, 1090, 1112, 1135). One has arrivals on all
  three turns, as QA's.
* One turn from each original save, planets under three units of people: over
  246 planet turns of the computers people arrive on 151 in the port and 144
  in the original (19.8 and 18.2 units).

With the order corrected, 33 games each for four choices of marks at Tarsin
(III; IV; II and IV; II to IV): nobody leaves Drakka I in any of the 132, and
someone has come by turn 205 in 5, 9, 10 and 6 of 33. Before, with II to IV
marked, it sent people in 31 of 32. The original had no arrivals in 8 games;
at the port's rate that comes about 1 time in 9, so it settles nothing. On the
saves the people arriving on small planets are nearer the original's than
before (install 10321 against 10241, was 10508; long game 9028 against 8333,
was 9495).

A migration mark near three quarters full goes the same way: Tarsin II fills
0.7492 of its room at the check of the turn ending on 201, and its mark goes a
turn earlier when a little more people arrive (turn 201 in 15 of 32 games,
turn 202 in 16, turn 203 in one).

Measured with `crates/moo3-sim/tests/new_colony.rs`.

## How many leave a planet (QA, 2026-12-28)

QA saw more people leave Achird I in the port than in the original on three
turns of the KLACKON game (0.440 against 0.165, 0.836 against 0.539, 0.406
against 0.354). That is chance. The original's saves keep how many people left
each planet on the turn just played, so each pair of saves a turn apart was
set against the port's own spread over 12 to 40 dice
([plan](../plans/emigration-spread.md)):

| | Original | Port, mean |
|---|---|---|
| Achird I, 17 turns | 5.05 | 6.06 (z -1.5) |
| All KLACKON planets, the same turns | 36.90 | 36.85 |
| Every empire, KLACKON saves, 17 turns | 1727.11 | 1686.04 (z +6.8) |
| Every empire, long game and small sets, 78 turns | 691.10 | 675.02 (z +4.9) |

The last two rows were a real gap, the other way round: the port sent about
2.4 percent too few. Its walk left out wormholes and systems an empire holds
without a planet. With both in (network protocol 74;
`PastRules::migrants_stop_at_old_systems` keeps the old walk for older saves):

| | Original | Port, mean |
|---|---|---|
| Every empire, KLACKON saves, 13 turns | 1323.66 | 1307.34 (z +2.9) |
| Every empire, long game, 70 turns | 691.07 | 687.20 (z +1.2) |

**Left.** Quinnipiac 2 in the KLACKON saves still sends more in the original
on every turn (0.18 to 0.25 against 0.14 to 0.17), with the same growth. The
cause was not found. The saves after the gift also hold orders the player gave
which the port's run does not.

Measured with `crates/moo3-sim/tests/emigration_spread.rs`.
