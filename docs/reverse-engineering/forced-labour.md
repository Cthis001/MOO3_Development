# Forced labour

Pass 104. Each empire's turn (empire slot 44, `0x6736f0`) runs a forced
labour step (`0x6838d0`) just before its planets' turns: it takes
labourers ("forced labour units", FLUs) from its planets' people, hands
them to planets whose economy areas have room, and loses some each turn.
A labourer in an area raises that area's capacity. Ported for organic
labourers in `crates/moo3-sim/src/labour.rs`.

## The tables

`ForcedLabor.txt` is loaded by `0x682ef0` into globals from `0x9c7148`:

| Table | Where | Read by |
|---|---|---|
| `FLUbasevals` `ExpireChance` | `0x9c7148` organic (3.25), `0x9c7150` robots (3) | survival checks |
| `FLUbasevals` `OppressFactor` | `0x9c7158` organic (0.75) | organic survival |
| `FLUbasevals` `CapacityIncrease` | `0x9c7160` | nothing |
| `FLUbasevals` `Maintenance` | `0x9c7168` (8) | robots' upkeep (area slot 15, `0x669d00`) |
| `EthosVals`, `SocietyVals`, HabRing factors | `0x9c7170`, `0x9c71a8`, `0x9c71c0` | robot survival only |
| Lottery (robotic column) | `0x9c7220` balls 150, `0x9c7228` multiplier 10, `0x9c7230` cutoff 0.15 | robot weights only |
| `FLUSource1` | `0x9c7238`, rows of 0x18 | `[0][0]` Domestic Special (9), `[0][2]` Domestic Aliens (3) |
| `FLUSource2`, `UnrestPopMods`, `DisenfranchisedLevels` | `0x9c7268`, `0x9c7298`, `0x9c72c8` | not on the organic path |
| `FLUModifiers` | strings from `0x9c72e0` | never read |
| `PopulationPerFLU` | `0x9c7200`, `0x9c7208` | read as integers (1, 1) |
| `PopulationPerEmancipatedFLU` | `0x9c7210` | 0: the game asks for the table by a name spelled unlike the file's (`...FLU`, the file has `...Flu`) and never finds it, so the shipped `0.1` is not read at all |

The port loads only what the organic path reads (`rules::labour`).

## Labourers

`tOrganicFLU` (vtable `0x9281c0`, 12 bytes, constructor `0x682b30`) keeps
its kind at `+4`, race at `+8` and species at `+9`. Kinds (`0x682a30`):
Mine 0, Bio 1, Com 2, Manu 3, Mick 4, Econ 5, Gov 6, Hapy 7, Sci 8.

`tRoboticFLU` (`0x928180`, constructor `0x682c90`) comes only from
`FLUBot` items, through AI planet slot `0x54` (`0x651c10`). The one
shipped `FLUBot` item, ComBots, would become a ground unit instead, but no
queue ever offers it (economy-turn.md, "Ordering a building"), and the
other "Bots" items are area buildings. So robots never exist in a shipped
game and are not ported (their survival `0x682d90`, upkeep and lottery
are noted above only).

Labourers live in three places:

* an economy area's list (area `+0x20` count, `+0x24` data), for kinds
  that work there;
* the planet's own list (colony `+0x15c`), for kind 7;
* the empire's list (`+0x27c`), for kind 5.

## The step (`0x6838d0`)

It runs only when empire setting 3 (`+0x1fc`, "no slaves") is 0. The
setting is 1 when the empire's `SlaveOppress` value for its species and
government is -1; the shipped table has none, so every empire may hold
labourers. After the start only the player changes it, with the Empire
screen's Allowed and Disallowed (order 22 with setting 3, `0x678d80`); a new
government leaves it, and no computer empire sends it. When it changes to 1,
`0x67d320` frees them all, which adds `PopulationPerEmancipatedFLU` people
each: none. A region taken by an empire that forbids it is freed as well
(`0x6bcb28`). The setting also counts, as 1 point at most, in how the two
empires' governments take to each other (`0x5b1da0`). In the port:
`Empire::no_labourers`, `labour::free`.

Just before, `0x673550` runs each of the empire's own labourers' survival
check (slot 5) and deletes those that fail (counted at `+0x624`).

1. **New labourers** (`0x683560`). For each planet, its people are planet
   slot 19 (kind 1): the regions' populations, each truncated. With more
   than 4, and a roll in `[0, 100)` below the people, it gives
   `rng(0, round(Domestic Aliens))` labourers, so 0 to 2, each of a
   random kind `rng(0, 9)`, with the race and species of the planet's
   first population entry. Then each region's two specials, when their
   class is `SpFLUGen` (special slot `0x30`), found or not: a roll in
   `[0, trunc(Domestic Special))` whose answer is dropped, then that many
   labourers (9) of the special's kind (`+0x48`, slot `0x6c`), species
   (`+0x40`) and race (`+0x44`). The step leaves out a generator
   whose race number is the empire's (empire `+0x81`), but the two are never
   the same: `0x6cb3a0` gives each empire's own race record the empire's
   slot plus 4 (the autosaves hold 4 for the New Orions, 5 for the person,
   28 and up for computers), and a generator's race is a row of the race
   table, 0 to 3. So every generator gives its labourers. Until 2026-12-24
   the port compared the race table's number instead, and an empire of race
   0 got nothing from most generators: on turns 196 to 200 of the KLACKON
   game the computers' areas took on 252 labourers where the original's took
   on 506 (counted by area). Now their
   labourers are within about 1% of the saves (4 to 7% short before; plan
   9.65). The first kind of labourer is of the planet's first people
   (planet slot `0x2a8`). The port's `labour::recruit` does both.
2. **Wants** (planet slot `0x4c8`, `0x6a3ab0`). Each planet fills a want
   per kind, organic and robotic:
   * kind 7: half its regions, rounded, less the labourers it has, when
     that is more;
   * each region's two general areas (region slot 59, `0x6c13e0`, area
     slot 16) add `round(capacity without the bonus) - their labourers`
     to their kind: Mine 0, Farm 1, Industry 3, Recreation 4,
     Government 6, Research 8. Military areas and spaceports have no slot
     16. A want can go below 0.
3. **The lists.** For each kind with a nonzero want, the planet is added
   to that kind's list (`0x4201c0`), with weight `(1000 - planet value) /
   10` (planet `+0x168`, slot `0x45c`; see "The planet's value" in
   [`ai.md`](ai.md)). Kind 7's weight is planet slot `0x4cc`, a loop that
   always gives 0, and a weight of 0 is not added. The lists
   (`0x6843e0`) are squared lists with a floor of 0.2 of the average, as
   in `crate::ground::weighted_pick`.
4. **Handing out**, each new labourer of kind `K` in turn:
   * a start kind `b` is drawn from a plain list of kinds 0 to `K`, weight
     1 each and 2 for `K`, kind 2 left out;
   * going up from `b` to `K`: kind 5 goes to the empire's list when a
     roll in `[0, 3)` is above 1, and the labourer is placed; kind 2 is
     skipped; any other kind with a nonempty list draws a planet, sets the
     labourer's kind and offers it (below). Taken, the planet's want
     drops by one, and at 0 it leaves the list. Either way the upward
     pass ends there;
   * not placed: the same from `b` down to 0;
   * a labourer nobody takes is deleted.
5. **Offering** (planet slot `0x4d8`, `0x6a3c00`). Kind 7 joins the
   planet's list. Other kinds go to an area: 0 Mine, 1 Farm, 2 Military,
   3 Industry, 4 Recreation, 6 Government, 8 Research; kind 5 has none.
   Region slot `0xdc` (`0x6c1490`) lists the general areas of that type
   with fewer labourers than `round(capacity without the bonus)`. None:
   refused. Otherwise one is drawn from a plain list with weight
   `round((capacity - labourers) × 3 × (5 - region factor) × max(10 -
   idle, 1))`, where the region factor is region slot 10 (`+0x40`, 1 in
   the port) and idle is planet `+0x48` (planet slot `0x80`), and the
   area takes it (area slot 8).

**The save keeps the count (2026-12-28).** The step adds up, in the empire's
accounts (`+0x5d8`, slot 266), the planets that gave labourers (`+0xd0`), the
labourers they gave (`+0x50`) and the generators that gave (`+0xc8`), and an
autosave still holds them (`Accounts::field_c8` and `field_00[20]`). Over
1,275 empire turns 1,169 planets gave where the odds above give 1,218 (1.7
sd), 0, 1 and 2 labourers equally often: the rule holds
([plan](../plans/flu-rates.md)).

## Losing them

Area slot 1 (`0x6699d0`) runs each labourer's survival check with the
area's region, deletes those that fail (counted at empire `+0x4c`), then
lets go of any above `round(capacity without the bonus)` of each type
(slot 17, `0x669fb0`). An area with no owner frees them all (slot 10).

Organic survival (`0x682c10`): the labourer stays when `ExpireChance +
OppressFactor × slave oppression` (empire slot `0x198`, `+0x204`) is
below a roll in `[0, 100)`.

**When (plan 9.45).** Region slot 80 (`0x6bd4c0`) runs area slot 1 on the
region's three areas (slot 10 first when nobody holds the region). Region
slot 78 (`0x6bcc40`) calls it, in each star's turn at the end of the turn:
after the specials' countdown, before the region's people grow. So a
labourer works at least the turn it comes in. The port ran the check at the
start of the next turn's step until then; now `GameState::lose_labourers`
does it here. The empire's own list is still checked at the step's start.
Kind 7 labourers on the planet's list are never checked.

**Comparing losses between games.** Games played on from one save share one
stream of dice, shifted by the orders, so the same low roll can take the same
labourer in several of them. Achird I's government area lost one of two in 5
of 6 games on turn 201 for that reason and by luck; its room is 2.0, not near
1.5 ([plan](../plans/9.8-forced-labourer-loss.md)).

## What they do

Area capacity (slot 18) asked with its bonus adds `0x66a790` when the area
has labourers: each organic labourer adds a tenth of the empire's slave
oppression when that is above 0 (robots would add a tenth of the robot
level). The farm clamps at 0 before adding it, mines and industry after;
research, government and recreation never clamp; military areas take no
bonus. The output step asks with the bonus; the wants and the offer ask
without it. The labourers on the planet's and the empire's lists have no
effect on capacity (`FLUModifiers` is never read). The empire's own
labourers make money instead (pass 221, below).

Region population kind 8 (`0x6be100`) counts robots (both of its terms
use type 1); it is shown only, as jobs use kind 0.

## Economic labourers (pass 221)

After the step, slot 44 calls slot 267 (`0x678b70`). It clears the
empire's accounts (`+0x5d8`, 0x36 words), adds every planet's into
them (planet slot `0x4d0`), then calls slot 332 (`0x674280`). That goes
over the empire's own list (`+0x280` count, `+0x284` data). Each
labourer whose slot 8 is 0 (organic; robots give 1) adds 20 AU, or
100 AU when its species (slot 10, `+9`) is 18. The sum goes to
`+0x654`, the accounts' `+0x7c`, and slot 44 at once adds it to the
treasury (slot 276, `0x6338a0`, `+0x9c`). The finance ledger shows it
as "Economic FLU production" (`0x420b50` case 4). The count of turns
until the treasury runs dry (slot 281) and the finance adviser's net
count it as income. It runs whether or not the empire may hold
labourers.

Vunuurlis in autosaves 6 to 10 keeps one such labourer, and its saved
accounts hold the 20. The port had made the turn 20 AU short. Its
treasury now matches in three of its four turns; the fourth is 2 AU
off. Autosave compare: treasury 22 to 25 of 36.

## In the port

* `rules::labour::LabourRules`: the values the organic path reads.
* `labour::empire_turn`: the step above, run for every living empire
  before the planets' turns (`GameState::forced_labour`, its own random
  stream), with each planet's area room from
  `homeworld::labour_capacity` and the value its last turn left
  (`planet_value::Valuer::kept`, since network protocol 160).
* `Region::labourers`, `Planet::labourers`, `Empire::labourers`, all in
  the state hash.
* `economy::capacity_with` adds `labour_bonus`; `Ledger::idle` keeps
  planet `+0x48` for the next turn's offers. Government, military and
  recreation areas now have a capacity (`GovCap`, `MilCap`, `RecCap`),
  though only forced labour reads it.
* Planets nobody owns let their labourers go.
* Saves bring labourers in (pass 176): an area's, a colony's (kind 7) and
  the empire's own, each with its kind, race and species.
* `labour::economy_income` is slot 332. `Empire::labour_income` (hashed)
  keeps it, paid into the treasury right after the step. A save brings it
  in from the accounts' `+0x7c`. `GameState::cash_flow`, the finance
  adviser's net and the client's ledger read it.
