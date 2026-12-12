# Diplomacy

How empires meet, what they think of each other, and when they fight.
Ported in `moo3_sim::diplomacy`; the tables are `moo3_data::rules::diplomacy`.

## Pass 44: relations, contact and the turn

### The relation record

The original keeps one `tCivRelationship` record (`0x178` bytes, vtable
`0x916650`) for each pair of empires that has met, in a map keyed by the
two ids as one 16-bit number, the lower id in the high byte (`0x5b57c0`
finds one, `0x5c0960` adds one). `0x5b36a0` looks a pair up in either
order. The fields we know:

| Offset | What |
|---|---|
| `+4`, `+5` | The two empires, lower id first |
| `+8` | Stance: 0 enforced peace, 1 treaty, 2 no treaty, 3 war |
| `+0xc` | Contact level; 0 means contact was lost |
| `+0x10` | Relation, -200 to 200 (`RelationBar` names its 17 bands, `0x5c07d0`) |
| `+0x12` | Base relation, which the relation drifts back to |
| `+0x14` | Every change to the relation is added here too |
| `+0x16` | Turns at war since the last act of war; after a lapse, a countdown |
| `+0x18` | Turns of enforced peace left |
| `+0x1c` | The declaration of war (a message object) |
| `+0x24`/`+0x28`, `+0x38`/`+0x3c` | Lists of agreements (types 6, 8 and 15 are counted by `0x5b2fb0`, `0x5b2f20`, `0x5b3030`) |
| `+0x2c`, `+0x30` | Two more message objects; `+0x30` is the treaty in force |
| `+0x40`, `+0xd0` | Each side's view of the other, `0x90` bytes: the lower id's at `+0x40` (`0x5b3780`) |
| `+0x164`/`+0x168` | A log of the modifiers applied to the relation |
| `+0x170` | A trade multiplier (`TradeAmt`), reset to 1 each turn |

A side block:

| Offset | What |
|---|---|
| `+0` | Casus belli, -200 to 200 (`CasusBelli` names 17 bands, from "demand extermination" to "demand alliance") |
| `+2` | Every change to the casus belli is added here too |
| `+4` | `BaseCore` modifiers received |
| `+6` | The governments' view of each other (below) |
| `+0xc` to `+0x12` | Four counters, probably turns since the last proposal of each kind (peace, treaty, trade, exchange) |
| `+0x14` to `+0x1e` | Core reactions `CRTreaty`, `CRPeaceT`, `CRTradeM`, `CRExchng`, `CRDipGon`, `CRLarges` |
| `+0x20` | Diplomacy has broken down (below) |
| `+0x2c` | "This means war" count (`MeansWar` modifiers from messages, never below 0) |
| `+0x2e` | The count at which the empire is ready to declare war |
| `+0x3a` on | War losses: troops, hulls, population, planet value, planets (`WarLossValues`) |
| `+0x50`/`+0x54` | Per-message-type slots, used by orders 88 and 89 |

### Hostility

`0x5be180` decides whether two empires fight when they meet (find
battles, a system's turn, the AI). An empire never fights itself and
always fights an empire it has no record with. With a record, they fight
unless the stance is enforced peace, or a treaty with the treaty object at
`+0x30` in force (`0x5b2f00` returns its type, or -1 when there is none).
So empires that have met and signed nothing (stance 2) fight, as do
empires at war. `0x5be1d0` is the opposite question with one difference:
an empire is at peace with itself.

### Meeting other empires

Each system's turn (`tSystemImp` slot 44, `0x6da280`) calls `0x6db9c0`:
when the system's owner has planets there (`tSystemImp` `+0xc`, the count
of its planets in the system, read by slot 75), every empire that also has
planets there, at a star one warp lane away, or two warp lanes away, is
marked as seen (empire slot 327 sets bit `e` of `+0x6b4`). Off-road links
(`tOffRoadLane` slot 15 returns 1) do not count. The same pass marks the
neighbouring systems explored. The seen bits are cleared only when the
empire is made (`0x6714a0`).

Each empire's turn (`tEmpire` slot 44, `0x6736f0`) calls `0x67b3b0`: for
every other empire, contact is made (`0x5bd720`, level 1) when it has been
seen, or when both are Orion Senate members (`0x5c0c40` gives their
Senate seat, -1 for none); otherwise contact is lost (`0x5bdb90`). Senate
members also all meet when the Senate forms (`0x5c1000`) and when an
empire joins it (`0x5c0ed0`). The Senate is plan 5.4; the port has none.

`0x5bd720` raises an existing record's contact level (telling the local
player `ReestablishContact`) or makes a new one (`FirstContact`). A new
record (`0x5b14f0`):

* base relation = `SpeciesBaseRel` for the two species families (empire
  `+0x80`; the lower id's family picks the column, the other's the row)
  plus both empires' `BaseRel` modifiers. The relation starts there;
* stance 2, nothing at war;
* the governments' view and the war limits (`0x5b1da0`, below);
* each side's core reactions are its own empire's modifier totals
  (`0x5b3850`).

Losing contact (`0x5b1c20` with 0) tells both empires' AIs, sets the
stance back to 2, drops every agreement and pending message and the
declaration of war, and clears each side's casus belli and messages
(`0x5b4a70`).

### The governments' view

`0x5b1da0`, at the start of every relation's turn: `GovBaseRel` for the
two governments (empire `+0x90`; again the lower id picks the column),
less the square of the difference between their slavery flags (empire
`+0x1fc`, set at the start when the species and government allow no slaves,
`SlaveOppress` -1), at most 40. Both sides get the same value.

The war limits: both empires' `MeansWar` modifiers go into one list and
are summed; the lower id's side gets the sum held to 1 to 8, the higher
id's the plain sum (the original sums the list a second time and does not
clamp it). The race table gives most races `MeansWar+=2`.

### The tables

`0x5bf110` loads `BaseRelations.txt` into a block at `0x9e3844`, by
position (column, then row), each cell through `atoi`:

| Table | Where | Size |
|---|---|---|
| `SpeciesBaseRel` | `+0` | 21 by 21 (the sheet has 20) |
| `GovBaseRel` | `+0x6e4` | 11 by 11 |
| `RelationBar` | `+0x8c8` | 17 |
| `CasusBelli` | `+0x90c` | 17 |
| `PerceivedImage` | `+0x950`, `+0x960` | 4 and 4 |
| `RelationsGravitation` | `+0x970` | 10 |
| `WarLossValues` | `+0x9a0` on (fixed point) | 7 by 2 |
| `LapseParams` | `+0x998`, `+0x99c` | `PreLapse` 4, `PostLapse` 5 |

Several `GovBaseRel` cells in the Despot column start with an en dash
(byte `0x96`) instead of a minus sign; `atoi` reads them as 0, and so does
the port.

`ForeignRelations.txt` goes into a block at `0x9d91f4`: 34 message types
of `0x40` bytes (`CRMinAsk` `+8`, `CRMaxAsk` `+0xc`, `CBMinAsk` `+0x10`,
`CBMaxAsk` `+0x14`, `AskingCheck` `+0x18`, `LottryWt` `+0x1c`, `MaxRefuse`
to `MaxCounter` `+0x20` to `+0x2c`, then the four modifier lists), then
`DeclareWarChecks` (`+0x880`, six rows of four), `SenateSanctions`
(`+0x8e0` on), `TradeAgreementValues` (`+0xa70`), `TradePronounce`
(`+0xa50`), `EmphasisModifiers` (`+0xb88`) and more. These are for the
messages (next pass).

### The turn

`0x5be770` runs in the galaxy's ageing step after the treasury. It walks
every record in map order (`0x5b2420` on each), then applies the size
check. The port runs it at the end of the ageing step, right after
marking who has seen whom and making contact, which the original does
during the systems' and empires' own turns.

`0x5b2420`, one relation:

1. Reset the trade multiplier; recompute the governments' view and the war
   limits.
2. Out of contact, the relation moves one point towards the base. Nothing
   else happens, and no random numbers are drawn.
3. In contact:
   1. At war, the war counter goes up; if either side's "means war"
      count is above 0, the counter and both counts go back to 0. Once
      the counter is above `PreLapse`, the war lapses with a chance of
      relation / 4 (relation / 2 when it is not above 0) plus the counter
      squared, in percent, rolled 1 to 100. A lapsed war goes back to
      stance 2, drops its declaration, and the counter becomes
      `PostLapse` (which then counts down).
   2. Not at war, the counter counts down to 0.
   3. With turns of enforced peace left, the stance is enforced peace and
      one turn is used; when the last one is used, the local player is
      told the peace has expired.
   4. With no peace left and not at war, the stance becomes 1 when there
      is a treaty or an agreement (`+0x30` or `+0x38`), else 2.
   5. The values drift. Each step rolls 1 to 10, takes that row of
      `RelationsGravitation` (1, 1, 1, 2, 2, 3, 3, 4, 5, 6), and moves the
      value that far towards a target (up when equal), adding the step to
      the value's change field too. In order: the relation towards the
      lower casus belli, then the higher; each agreement and message
      object's turn (slot 18); each casus belli towards the relation; each
      casus belli towards the base; the relation towards the base.
   6. Each empire's war counters (slot 308) go up for war and for two
      flags of the other side.
4. Each side's turn (`0x5b3a20`), the lower id's first:
   1. Four counters (`+0xc` to `+0x12`) go up, and the one for the kind
      of message at `+0x64` (peace 16 to 20, treaty 21 to 24, trade 25 to
      30, exchange 31 to 33) goes back to 0: probably turns since the last
      proposal of each kind.
   2. The local player hears that enforced peace is expiring (three turns
      left) or has expired.
   3. The side's outgoing messages are handled: a broken treaty or trade
      agreement or a declaration of war (result 8) costs every core
      reaction 10. (Messages are the next pass.)
   4. Two flags of the side (`+0x28`, `0x20` and `0x10`) apply a modifier
      list.
   5. War losses: troops x 2, hulls x 1, population x 4, planet value x
      0.01 and planets x 4 (`WarLossValues`), summed; when above 0 its
      square root, times `VictimMult` 1.5, raises the side's casus belli
      (lowers it when not at war, or when the side's `+0x30` is 3,
      perhaps a holy war), and times `EnemyOfEnemyMult` becomes `DiploPts`
      between the other empire and every empire at war with this one
      (`0x5bdd60`) that it is in contact with. Before the war, the same losses times the
      `MeansWar` column add to the "means war" count. The port does not
      count war losses yet.
   6. In contact: each core reaction moves 10 towards the empire's own
      modifier total, or to it when within 10 (`0x5b37b0`). Diplomacy has
      broken down (`+0x20`) when `CRDipGon` plus the attitude (below) is
      below -100. Every core reaction below -200 takes the difference off
      the casus belli, which stops at -200.
   7. The side's AI runs (slot 4 of `+0x48`).

The attitude (`0x5c7d70`, the declaration of war's slot 5): (relation +
casus belli) / 4, plus `BaseCore` up to 60, plus the governments' view.

Then the size check: the galaxy's planet count (`0x4039a0`, each star's
`+0x54`) divided by 8. An empire owning more planets than that (empire
slot 54, summing its systems' counts) gets `DiploPts` of the difference
(negative), tagged `OrbtLimt`, on every relation it is in contact with.

### Diplomacy points

`0x5b1fa0` applies a `DiploPts` modifier to a relation. The change is
damped by how far the relation already is in that direction:

* a gain is cut to two thirds when the relation is 67 to 133 and to a
  third from 134 up. The original compares the relation as an unsigned
  16-bit number, so a negative relation also cuts a gain to a third;
* a loss is cut to a third when the relation is 0 or above or -134 or
  below, to two thirds from -133 to -67, and doubled from -66 to -1.

Then both empires' `PositvDP` (gains) or `NegatvDP` (losses) multipliers
apply, and the change is held so the relation stays within -200 to 200.
The change goes to the relation and its change field, and the modifier
is logged. The same routine handles `EnfPeace` (enforced peace for that
many turns if longer than what is left; the stance becomes 0 and the
declaration of war is dropped), `TradeAmt` (`*`: the trade multiplier)
and passes anything else to the side's handler `0x5b4b50` (`CRTreaty` and
the other core reactions, `BaseCore`, `CasusBel` damped like `DiploPts`
and multiplied by `PositvCB`, `MeansWar`), which logs what it does not
know.

### Not ported yet

Treaties, agreements and the messages that make them; war losses; the
Senate's contact; the local player's notices; the empires' war counters.
