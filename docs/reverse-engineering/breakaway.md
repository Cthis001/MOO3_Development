# Planets breaking away, and bankruptcy

Plan item 5.7 (the bankruptcy death) and the revolts it shares its code
with. Ported in `crates/moo3-sim/src/breakaway.rs`, the end of the turn in
`state.rs` (`deaths`, `money_left`, `cash_flow`) and
`moo3_sim::empire::turns_until_broke`. Addresses are in the GOG v1.25
`moo3.exe`. The planet's vtable is at `0x92a774` (the label file's
`0x92a76c` is 8 bytes early); the empire's at `0x926958`.

## A planet breaks away (planet slot 140, `0x69d5b0`)

Called with a reason (the empire's `+0x88` keeps it when the planet was
the capital):

| Reason | When | Caller |
|---|---|---|
| 1 | every region with people is in revolt | the planet's ownership check (slot 360, `0x69c8b0`) |
| 3 | its empire went bankrupt | empire slot 284 (`0x675e50`), for each of its planets |

(Reason 0 is a conquest and 2 a planet whose people died out; those go
through `0x6a2c40` directly, not through slot 140.)

1. The people most of the planet is (planet slot 170, `0x6958a0`: the first
   entry of the list `0x695b60` makes, species and number) are matched against every other
   empire present in its system (system slot 27 count, slot 28 each, in
   the order they arrived), by the empire's race pair (`+0x80`, `+0x81`,
   slots 93 and 94). The first match is the heir.
2. Failing that, the same search runs over each system one lane away
   (system slot 17: its lanes; a lane whose slot 23 gives 0 is a star
   lane, 2 an off-road link, which is skipped; lane slot 16 gives the far
   end).
3. `0x6a2c40(reason, heir or 0xff)` takes the planet from its owner: the
   system's presence count for the owner drops, its build queues are
   emptied, its orbitals are deleted (below), the owner's items in its queues are cancelled, and if it was
   the owner's capital, empire slot 86 (`0x675ec0`) clears the capital
   and keeps the reason at `+0x88` (with fewer than two planets left, the
   heir is credited with the kill and takes the owner's artifacts). A
   reason 0 records a war loss (`0x5bed00`). The planet's owner becomes
   `0xff`.
4. With no heir, `0x4adbf0` founds an empire (below). With one, empire
   slot 90 (`0x6761d0`) takes the planet. Either way planet slot 138
   (`0x693c90`) sets the owner, and each region's set-owner (`0x6bca90`)
   puts a region that was another empire's at Unrest2, in revolt or content
   before. A gift does the same. (In the port `GameState::take`, from
   network protocol 64 on.)
5. The new owner's presence in the system rises, and planet slot 169
   (`0x698280`) gives it the planet (the AI's planet records, and the
   scan that explores the system).

### Its seats of government

A seat never changes hands. Planet slot 264 (`0x6a2eb0`) destroys every
`SystSeat` and `ImpeSeat` in a region's two general areas; the areas and what
else stands in them stay, and nothing is paid. It runs (plan 9.95,
`planet_buildings::lose_seats`):

* in `0x6a2c40`, for whatever reason, after the forces break up: the regions
  the planet's owner holds;
* in the ownership check (`0x69c8b0`), when a planet has too few people: every
  region, whoever holds it;
* in a region's set-owner (`0x6bca90`): a region of the planet's owner taken by
  another empire in a ground battle. Won back, it has no seat.

The system's main planet and the empire's capital are not touched by it.

### The areas in its queues

The queues are emptied item by item (`0x667370`, at `0x6a2ca8`, `0x6a2cba` and
`0x6a2ccc`), while the planet is still the old owner's. For an area this opens
its place again (`0x667630` with 2, `0x667450`, `0x6ae580`): the place keeps its
kind and region, only its state goes from 1 to 0. So the new owner finds a place
that is planned but not queued, which nothing uses or frees (original bug 81).

Seen in the original (2026-12-25): Tegmine III, given away on turn 201 of the
KLACKON game, had one place queued in the last save before it changed hands
(turn 202). In the first save after (203) nothing was queued, and one place was
planned and open: `(3, 0, 6)`, industry for region 6, still there on turn 205.
The place queued on 202 was a mine for region 3; the old owner's governor has probably
changed it for the industry before the planet went, in the same turn (no save falls
between the two).
Handing over comes after the planet AI's run in a turn (diplomacy is settled in
`0x5bea10`, from `0x4ac530`), so the new owner's AI first sees the planet a turn
later.

Another run shows the seat of government go: Que II, given away on turn 200,
has its `SystSeat` on turn 201 and not on 202, and keeps `SecurBrd` and
`Monumnts` in the same area.

A planet taken in a ground battle goes the same way: the port empties its queues
there too (`breakaway::empty_queues`; until protocol 30 it did not).

### Its orbitals

Right after the queues, every ship on the planet's own list (`+0x194`, count
`+0x198`) is deleted and the list and its slots cleared (`0x6a2d07`, `0x6a2d11`),
whatever the reason and with no report. Ships on the system's list stay.

Seen in the original's saves: star 21 planets 4 and 0 of the KLACKON game had 6
and 2 orbitals when they were given away, with no battle there, and none the turn
after. In the port `breakaway::lose_orbitals`; an orbital whose planet is not known
(`Ship::orbit` `None`) stays.

### What stands there

Areas and buildings stay but for the seats: nothing `0x69c8b0` or `0x6a2c40`
calls takes one. A planet that dies out is bare in the saves because the
bombardment that killed its people (`0x6c0620`) destroyed them too, and its last
turn as an owned planet cleared them away with their places (`0x6a5760`). See
[`dead-planets.md`](../plans/dead-planets.md).

### The forces there

`0x6a2c40(reason, heir)` breaks up the ground forces on the planet, after
its queues are emptied and before the capital, the war loss and the owner
are seen to. It walks the colony's list of forces (`+0x268` count, `+0x26c`)
from the first, and calls `0x59d920(-1, 0)` for each whose empire (`+0x1c`)
is not the heir: the units go back to their own empire's pool with a wait of
5, and that empire hears `GroundForceDisband`. The reason makes no
difference. The callers differ only in the heir they name:

| Caller | Heir | So |
|---|---|---|
| A gift or an exchange (slot 139, `0x69d840`) | `0xff` | every force goes, the taker's too |
| Slot 140, with an heir | the heir | the heir's stay |
| Slot 140, founding an empire | `0xff` | every force goes |
| Too few people (`0x69c8b0`, reason 2, or 0 when just struck) | `0xff` | every force goes |
| Every region held by one other empire (`0x69c8b0`, reason 0): a conquest | that empire | the conqueror's stay, a third empire's go |
| A planet destroyed (`0x6a27a0`) | the destroyer | its own go with the planet afterwards |
| The Guardian gone (slot 16, `0x6c6150`) | `0xff` | every force goes |

It does not touch the galaxy's ground battle list. A battle listed at the
planet goes at the next set-up (`0x59c270`), which drops an entry with no
colony or no other empire's force.

In the port `GameState::leave` does it for all of them
(`break_up_forces`), but a conquest, which `ground.rs` carries out in the
battle itself: there a third empire's forces break up as the planet falls,
where the original waits for the ownership check later in the same turn.

The number (`+0x81`) is not the race chosen at the start. Each empire of a new
game has a race record of its own, numbered slot + 4 (`0x4adaf0`, `0x6c9410`,
`0x6cb3a0`), so two empires that start with one race are two peoples. A
number is shared only by an empire that broke away and the people it came
from: they alone can be each other's heirs. And the planet goes by its people,
not its owner's: a conquered planet can go back to the empire it was taken from.

**Ported** as `Empire::kin` (whose people an empire's are) and
`homeworld::Peoples` (each people's number). Until protocol 45 the heir was any
empire of the owner's race. Within a system the port goes by the planets'
orbits, and lanes in the galaxy's order.

## A new empire (`0x4adbf0`)

* **Slot.** The game's count of empires made (`+8`) if that slot is free,
  else the lowest free slot from 1. Its player type is set to a computer
  (3, or 4 in some game modes). With no free slot nothing is made and the
  planet keeps no owner. The count only goes up, so slots are taken
  again only once 32 empires have been made. A dead empire's slot is
  emptied as it dies (`0x4ae1b0`): its relations go (`0x5c0670`), its
  senate seat (`0x5c0ed0`), its artifacts (`0x464c70`), its research
  (`0x559d20`) and the empire. The port keeps the dead until their slot
  is wanted and empties it then (`GameState::clear_slot`), keeping the
  dead empire's name and history for the HISTORY tab
  (`Events::fallen`). It also clears what the dead one had explored and
  who had seen it; whether the original does is not traced. It does not
  take the slot of a person, nor of an empire that resigned and still
  owns planets.
* **Race.** The species and number of the people most of the planet is, unless
  that species is above 7 and not 19 (natives, or nobody), when the old
  empire's are used.
* **Constructor** (`0x6b3b10` → `0x6714a0`): a player record with a flag
  (`0x6b3980`: a random one of the flags not taken) and the empire with
  its defaults, then empire slot 74 (`0x672c30`): the starting government
  (`0x685140`, as at the start of a game), its leaders, the treasury and
  the policies.
* **Knowledge.** For every research record, the old empire's entries are
  copied to the new one and its "known by" bit (`+0x1e8`) set as the old
  one's (`0x4af090`, `0x559a50`); the old empire's research tables are
  copied whole (`0x4af3a0`, `0x559b70`). Their effects are not: none of the
  four calls `0x55ec90`, which adds them (original bug 130). Nor is the
  ground equipment, which that code raises too. For an empire founded from the
  New Orions the five Antaran technologies are then set to state 0, not known
  (`0x55d3c0` with 0), so they stay with the New Orions, as the artifacts do. Their
  projects stay, with cost and points: `0x55ba30` leaves one in state 0 alone, and an
  artifact (`0x55d5a0`) makes it available again, all but done.
  So its troops start with row 0 of each equipment table and get better ones only
  from what it learns itself (original bug 234, seen in six such empires in the original's
  saves; [`ground-combat.md`](ground-combat.md), "Ground equipment"). The port does all of it
  in an original game since protocol 157 (`GameState::breakaways_start_bare`).
  In a game of version 1.3 the new empire has the effects of all it knows, and its
  ground equipment, and not the five (`GameState::breakaways_have_effects`, protocol 155).
* **The capital.** Empire slot 341 (`0x675c00`) makes the planet its
  capital (`+0x84`, reason `+0x88` = 4).
* **A name** (`0x63f020`, with the race's key): grown letter by letter
  from the race's last names (`0x63e700` with list 1); the Psilons' (`02`)
  from their first names; the Meklar's and Cynoids' (`30`, `31`) the
  pattern (`0x63fc40`); the races with fixed names (`90` to `96`) none.
* **Exploration** (`0x403f80(old, new, 1)`): every star the old empire has
  explored (star slot 51 above 1) is explored by the new one (slot 52).
* **Artifacts** (`0x464fc0`): it joins every artifact list the old empire
  is in, unless the old empire is the New Orions.
* **Ship designs** (empire slot 340, `0x676e40`): the old empire's are
  copied over.

## The ownership check (planet slot 360, `0x69c8b0`)

Run for every planet by its star's last step of the turn (star slot 63,
`0x6d4df0`, from `0x403a50`, after migration). For an owned planet:

* with few people, it is lost to no one (`0x6a2c40(2, 0xff)`,
  `LostPlanetPopDown`): when three times its people (slot 19, the
  regions' populations) is below 1, and either it has no people or its
  counter at `+0x78` is below 2. Any collateral damage to a region
  (`0x6c0620`: bombardment, ground battles, events, revolts) sets it to 5
  (body slot 7, `0x6af100`) and each planet turn takes one off
  (`0x699100`), so a struck planet keeps its last people for a few turns.
  That turn is part of an empire's (`0x6b5010`): once nobody owns the planet the
  counter stands still, and migrants from other planets never choose it again
  (original bug 219, `PastRules::nobodys_planets_calm`; in version 1.3 it runs
  down there too). Colony ships do not ask
  the counter and settle it.
  Lost with the counter still at 5, the reason is 0, a conquest. The
  constructor sets 0 and `0x6a27a0` (destroyed) -1. In the port
  `classes::Standing::struck`, read from saves too. Its regions
  with people go to the political unit of their race; those without are
  left with no race (`0xff`). The port's `few_people` and
  `GameState::abandon`. An outpost's planet has no owner (`0x462bc0`),
  so this never touches it;
* otherwise, if every region is in revolt (region slot 2 gives 4) or has
  no people, it breaks away with reason 1. The port requires at least one
  region with people.

An unowned planet with people goes to the empire with the most of them
(`NewColony`; pass 179, [`migration.md`](migration.md), "Who gets a new
colony").

## Bankruptcy

**Turns until the treasury runs dry** (empire slot 281, `0x677e40`):

* Expenses: budget items 9, 1, 0, 2, 3, 8, 7 and 5 (slot 277), tribute
  paid (slot 297, `+0x334`, when below 0) and interest on debt (slot 301,
  when below 0).
* Income: taxes (slot 33, `+0x30`), the senate's dues (`+0x338`), tribute
  received (`+0x33c`), the economy's forced labour (`+0x5d8`'s `+0x7c`),
  scrapping (`+0x3bc`, `+0x3c0`) and trade (`+0x334`) when above 0. The
  ledger's gifts from planets are not counted.
* With expenses at most the income: -1, and the bankrupt flag (`+0x8c`)
  is cleared.
* Otherwise, with `reserve` = twice the gross product (slot 274, from slot
  37) plus the treasury (`+0x9c`): when the treasury is below `-reserve`,
  0, leaving the flag as it is. Else `reserve` over the deficit, rounded
  up, and the flag is cleared.

**The flag.** Step 8 of every empire's AI turn (`0x654780`, for computer
empires and the local person alike) queues order 96 when the count is 0;
order 96 (`tEmpire` slot 1) sets `+0x8c`. A local person with fewer than
11 turns left gets an `EmpireBankrupt` report. Working the count out is
what clears the flag, so every caller clears it.

**Who works it out (9.5, 2026-12-21).** Every call through empire slot
281 (`CALL [reg + 0x464]`): the end of the turn (`0x4ac190`) and the AI's
step 8 (`0x654780`), both ported (`GameState::money_left`). The other
calls through `+0x464` are on planets, whose slot 281 is a value (`0x6a6ce0`,
`+0x168` times `+0xfc`): the battle's target choice `0x636880` (these notes
once took it for an AI ship budget that read the empire's count) and
`0x6a7a54`; `0x697aa0` (in the planet code, which divides the answer by
100) is taken to be one too. So nothing more clears the flag.

**Tribute (9.5).** Item 7 is the tribute paid over the game and the income's
tribute received is the received total (`+0x33c`, slot 299); both are in
the port's `cash_flow` now (see [diplomacy.md](diplomacy.md), "Tribute
(9.5)").

**The death.** At the end of the turn (`0x4ac190`), an empire that still
holds its capital, has the flag (slot 283) and whose count is 0 loses
every planet (slot 284: slot 140 with reason 3 for each) and dies with
reason 3 (`0x4ae1b0`).

## Not ported

Ported since this list was first written (rechecked in plan 9.1): the
reports (`LostPlanetPopDown` in `breakaway.rs`; `NewColony`,
`EmpireBankrupt`, `EmpireKilled` and `EmpireDied` in `state.rs`); a lost
capital's slot 86 (`GameState::capital_taken`: moral outrage, the
victim's artifacts to the conqueror, `EmpireKilled` and `EmpireDied`);
unowned planets taken by the race with the most people there
(`GameState::revolts` with `migration::claimant`, told `NewColony`); and
the new empire's flag (`GameState::found_empire`, `draw_flag`). Still
not ported:

* The new empire's leaders before the next turn (the port's turn gives
  it a ruler as for any empire without one).
