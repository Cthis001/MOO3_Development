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
| `+0x16` | Turns at war since the last battle or act of war ("Attacks and relations", below); after a lapse, a countdown |
| `+0x18` | Turns of enforced peace left |
| `+0x1c` | The declaration of war (a message object) |
| `+0x24`/`+0x28`, `+0x38`/`+0x3c` | Lists of agreements (types 6, 8 and 15 are counted by `0x5b2fb0`, `0x5b2f20`, `0x5b3030`) |
| `+0x2c`, `+0x30` | Two more message objects; `+0x30` is the treaty in force |
| `+0x40`, `+0xd0` | Each side's view of the other, `0x90` bytes: the lower id's at `+0x40` (`0x5b3780`) |
| `+0x164`/`+0x168` | A log of the modifiers applied to the relation |
| `+0x170` | A trade multiplier (`TradeAmt`), reset to 1 before each turn's orders and again at the start of the relation's turn |

A side block:

| Offset | What |
|---|---|
| `+0` | Casus belli, -200 to 200 (`CasusBelli` names 17 bands, from "demand extermination" to "demand alliance") |
| `+2` | Every change to the casus belli is added here too |
| `+4` | `BaseCore` modifiers received |
| `+6` | The governments' view of each other (below) |
| `+8`, `+0xa` | What the last planet the other gave was worth in goodwill, and the turns since ("Lasting goodwill") |
| `+0xc` to `+0x12` | Four counters, turns since the last proposal of each kind (peace, treaty, trade, exchange); a new record starts at 5 (`0x5b55ad`) |
| `+0x14` to `+0x1e` | Core reactions `CRTreaty`, `CRPeaceT`, `CRTradeM`, `CRExchng`, `CRDipGon`, `CRLarges` |
| `+0x20` | Diplomacy has broken down (below) |
| `+0x30` | Border policy: 0 quiet front, 1 defensive front, 2 total war, 3 holy war (starts at 1; read as 4 when there is no record; see `ai.md`, "Border policy") |
| `+0x2c` | "This means war" count (`MeansWar` modifiers from messages, never below 0) |
| `+0x2e` | The count at which the empire is ready to declare war |
| `+0x3a` on | War losses: troops, hulls, population, planet value, planets (`WarLossValues`) |
| `+0x24` | Set to -1 when the empire sends a pronouncement |
| `+0x28` | Flags: `0x20` declared war without cause, `0x10` with cause. Only the low four (sanctions, embargo, tribute) outlive the turn ("What a turn forgets", below) |
| `+0x50`/`+0x54` | Messages already read, which orders 88 and 89 answer by index |
| `+0x5c`/`+0x60` | Messages from the other empire, read in this side's next turn |
| `+0x64` | The kind of message this empire sent the other this turn, -1 for none; cleared every turn ("What a turn forgets", below) |

### What a turn forgets (plan row 8.4)

The computers choose their messages (`0x6210b0`) and answers (`0x620a70`) in
step 2 of the turn. Step 4 (`0x4ac0a0`) then builds every relation again from
the snapshot taken at the end of the last turn, and calls `0x5bebf0` ->
`0x5b1be0` -> `0x5b4b00` for both sides of every relation, whatever its state.
Orders run in step 5, the side turns in step 14, and the snapshot and autosave
follow. So:

* `+0x64` goes back to -1 (`0x5b4b06`). A computer sees the kind it sent last
  turn, and only that: it never sends one kind two turns running, but may after
  a turn's pause. In the original's saves it was set 252 times with a save
  following: 224 times empty the turn after, 28 times another kind, never the
  same. The counters (`+0xc` on) rise again from the turn after an offer.
* The loader keeps only the low four flags of `+0x28` (`0x5b54f3`,
  `and 0xf`). Declared war (`0x10`, `0x20`), and what answers and threats leave
  (`0x100` to `0x400`), hold for one turn's choices. So `OathBreaker` is paid
  once, and a demand gives one roll for war or a gift. In the saves none of
  these outlived its turn (22 of 22).

Port: `Diplomacy::start_turn`, after the computers' orders are worked out and
before any order is applied.

### Hostility

`0x5be180` decides whether two empires fight when they meet (find
battles, a system's turn, the AI). An empire never fights itself and
always fights an empire it has no record with. With a record, they fight
unless the stance is enforced peace, or a treaty with the treaty object at
`+0x30` in force (`0x5b2f00` returns its type, or -1 when there is none).
So empires that have met and signed nothing (stance 2) fight, as do
empires at war. `0x5be1d0` is the opposite question with one difference:
an empire is at peace with itself.

### Attacks and relations (QA's questions, 2026-12-25)

**Who may attack whom.** One rule for everyone, `0x5be180` above, asked when
battles are found (`0x4d0a50`). The matrix's Diplomatic Channels (no treaty) and
Trade Agreement do not stop a fight; a non-aggression pact, an alliance or
enforced peace does. Nothing looks at the relation again: the scheduler offers
Assault Planet to a side with ships when the other has planets, and the bombardment
step (`0x637080`) asks nothing of it but for the New Orions.

The relation does count in the mission the computer proposes, which is also what a
ceded battle is fought by: a trade agreement makes the stance 1, and a person's border
policy follows the stance ([ai.md](ai.md), "Border policy"). With a partner it is a
quiet front, so the proposal is Defend or Blockade Planet, never an assault. A person may
still choose Assault Planet. The port's policy for a person did not
follow the stance until protocol 125.

**Computer empires** go on attacking someone they trade with. Their choice of an
enemy (`0x630d20`, [ai.md](ai.md), "Attacks") asks `0x5be180` and for a border
policy above a quiet front; a trade agreement only divides the weight by 4, and
war doubles it. The task forces already there fight each turn the two are
hostile. In the original's saves (71 turns of one game) two pairs with a trade
agreement and no treaty had losses from each other, one on turns 87, 88, 92,
96, 97 and 99 and the other on 86 to 88, and stayed as they were.

**What an attack does to the relation.** It never declares war and never breaks an
agreement. The stance becomes war at one place, `0x5b34a0`, called only by a
declaration of war as it is read (`0x5c91b0`). All that the fighting code calls
in the diplomacy code is:

* the losses (`0x5becb0`, `0x5bed00`; "Pass 47: war losses"), which lower the
  victim's casus belli when not at war and raise its "means war" count, so that
  a computer victim comes to declare war by a message of its own;
* moral outrage at a planet destroyed (`0x5bed30`);
* **the quiet turns start again**: the results of every battle
  (`tCombatResultsForPlayer` slot 11, at `0x469310`) call `0x5bec80` ->
  `0x5b3490` for every empire of one side against every one of the other, which
  puts `+0x16` at 0. It does not ask the stance or who won, and a battle called off
  has results too. So a war lapses only after more than `PreLapse` (4) turns with
  no battle.

The port left the last one out until network protocol 42, so wars lapsed while they
were fought: in QA's game the Githi's war, begun on turn 60, ended on 69 with
battles on 63, 64 and 65 (`Diplomacy::note_battles`,
`PastRules::battles_let_wars_lapse`). Playing single turns from the original's saves
40 to 79, the count of a pair at war that fought is the next save's in 22 of 23
cases, 3 of 23 before.

### When a war is over (QA item 325, 2026-12-27)

A war shows in two ways. `0x42f1d0` names what two empires have for the Foreign
Matrix's lines and box and for the in-box's frame (`0x4355a0`): at war when the
stance is 3 **or** a declaration of war is held (`0x5be140` lists the messages in
force, kind 14 among them). The Victory screen's Current Relations State prints
the stance alone. "I am at war with" and the matrix's box ask for the
declaration alone.

They agree in the original because a war that lapses loses both at once: stance
2 at `0x5b264f`, the declaration deleted and `+0x1c` cleared at `0x5b2656`, in
the relation's turn. All of it is done before the turn opens, so the marks are
gone on the turn whose SitRep says the war has ended. In 71
of its autosaves 8 wars had just lapsed (`+0x16` at 5) and none held a declaration,
nor did any other of the 1,155 pairs not at war; 211 of 225 at war did.

Until network protocol 59 the port kept the declaration. The line stayed red for
good, and since `0x5b2b90` holds no treaty and no trade agreement while a war is
declared, the two could sign neither again. A game that carries such a
declaration drops it at the relation's next turn (the port's own step; the
original has none to drop). `PastRules::ended_wars_stay_declared`.

In QA's game the Tudu ended their war for turn 36 and declared a new one, read on
turn 43 (message 14). Victory was right on every turn; the matrix was wrong on
turns 36 to 42.

**Between two people too** (QA, 2026-12-31). Neither `0x5b2420` nor its caller
`0x5be770`, which runs every relation, asks who plays an empire, so a war two
people declared and do not fight lapses like any other. `WarLapse` is raised
only when the local player is one of the two. In QA's network game two such wars
ended after 8 and 9 quiet turns, at 36 and 44 percent
([replay](../plans/7.4-war-between-people-ends.md)).

### Meeting other empires

Each system's turn (`tSystemImp` slot 44, `0x6da280`) calls `0x6db9c0`:
when the system's owner has planets there (`tSystemImp` `+0xc`, the count
of its planets in the system, read by slot 75), every empire that also has
planets there, at a star one warp lane away, or two warp lanes away, is
marked as seen (empire slot 327, `0x67b470`, sets bit `e` of `+0x6b4`;
slot 328, `0x67b490`, reads it). A star has one list of links (`+0x48`), and
the pass skips those whose slot 15 returns 1: off-road links
(`0x6dd780`) do, warp lanes (`0x6dd910`) and **wormholes** (`0x6dd870`) do
not. So a wormhole counts as a lane does, as the first link or the second.
People on a planet nobody owns, outposts among them, do not count. The same
pass marks the neighbouring systems explored.

Slot 327 is called on an empire at three places, all in `0x6db9c0`:
`0x6dba1e` (the same star), `0x6dbabf` (one link) and `0x6dbb9e` (two). (At
`0x6acb73` a planet calls a slot 327 of its own.) The seen bits are cleared
when the empire is made (`0x6714a0`) and **every turn**, in slot 9
(`0x672960`, at `0x672bf9`; `0x4ac0a0` runs it for every empire through
`0x6b4080`). An empire sees only who is near this turn.

Each empire's turn (`tEmpire` slot 44, `0x6736f0`) calls `0x67b3b0`: for
every other empire, contact is made (`0x5bd720`, level 1) when it has been
seen, or when both are Orion Senate members (`0x5c0c40` gives their
Senate seat, -1 for none); otherwise contact is lost (`0x5bdb90`). Senate
members also all meet when the Senate forms (`0x5c1000`) and when an
empire joins it (`0x5c0ed0`).

**Nothing else makes contact.** `0x5bd720` is called at `0x67b43d` (in
`0x67b3b0`), `0x5c1060` (in `0x5c1000`), and `0x5c0f24` and `0x5c0f74` (in
`0x5c0ed0`). No battle, bombardment, invasion, task force on the move or spy
calls it, and `0x5be180` takes an empire with no record for an enemy: empires
that never met attack each other and stay strangers. The original's saves show
it: Mochlamg blockades Aequaanor's star from turn 66 to 72 with no record
of it on turn 73, and Sazaulazet stands at Aloliss' from 81 to 87 with none on
88.

**When.** `0x6736f0` runs in ageing the galaxy, after the turn's combat, for one
empire after another: its systems' turns (`0x6b5010`: the planets, then the
marks above, then the colony ships landing), then contact (`0x673831`), then the
rest. Migration (`0x6b6260`) and the planets' ownership check (`0x403a50`,
`0x69c8b0`) come after every empire's turn. A colony ship only puts people
down and the check gives them the planet, so a planet gained by landing,
migration or revolt makes contact on the **next** turn.

**Ported** as `diplomacy::mark_seen` and `GameState::make_contact`, run after
the landings. Until network protocol 37 the port followed lanes only, went by the
owners at the turn's end (one turn early) and never forgot whom an empire had
seen (`PastRules::contact_by_lanes`). In the original's own saves no pair was
seen to lose contact and make it again, so the forgetting rests on the code
alone.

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

**The bands (pass 7.4, 2026-12-17).** `0x5c07d0` (relation) and
`0x5c07a0` (casus belli) count up from band 0 while the *next* bar is
below the value: they read the bars from `+0x8cc` and `+0x910`, one past
where `0x5bf110` loads `RelationBar` and `CasusBelli`. So band `i` runs
up to bar `i + 1`, the first bar is never read, and a value of 0 is band
8 (between -44 and 45 in the shipped `CasusBelli`). The port had counted
from the bar itself, one band higher everywhere (border policies, the
messages' checks, the trade asks, the choice of enemy);
`foreign_ai::band` now reads as the original does. In the original's
saves a computer empire with a defensive front and a neutral stance
moved it 14 times in 54 empire turns (26%); band 8 gives 28% and the old
band 9 gave 20%.

Five `GovBaseRel` cells in the Despot column (Corporate -2, Democracy -5,
Parliamentary -4, Republicanism -3, Unification -3) start with an en dash
(byte `0x96`) instead of a minus sign. The reader passes over it, so they
are **+2, +5, +4, +3 and +3**: seen in the running game's memory (the block
at `[0x9e3844]`, `+0x6e4`) and in its saves. The port had them as 0 until
protocol 132 ([`original-bugs.md`](../original-bugs.md), row 226).

`ForeignRelations.txt` goes into a block at `0x9d91f4`: 34 message types
of `0x40` bytes (`CRMinAsk` `+8`, `CRMaxAsk` `+0xc`, `CBMinAsk` `+0x10`,
`CBMaxAsk` `+0x14`, `AskingCheck` `+0x18`, `LottryWt` `+0x1c`, `MaxRefuse`
to `MaxCounter` `+0x20` to `+0x2c`, then the four modifier lists), then
`DeclareWarChecks` (`+0x880`, six rows of four), `SenateSanctions`
(`+0x8e0` on), `TradeAgreementValues` (`+0xa70`), `TradePronounce`
(`+0xa50`), `EmphasisModifiers` (`+0xb88`) and more. These are for the
messages (next pass).

### The turn

`0x5be770` runs in the galaxy's ageing step after the treasury. It runs
the senate's turn (`0x5c19e0`), walks every record in map order
(`0x5b2420` on each), then applies the size check. Each record's turn
returns whether either side's turn (`0x5b3a20`) read, for the local
player, a message with status 8 (a new one, proposals too) other than kinds
9, 10 and 14 (those have reports of their own); if any did, the local player gets one
`PendingMessages` report, with no values, before the size check (ported
for every empire, plan 9.9). The port runs it at the end of the ageing step, right after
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
      30, exchange 31 to 33) goes back to 0: turns since the last
      proposal of each kind.
   2. The local player hears that enforced peace is expiring (three turns
      left) or has expired.
   3. The side reads the messages the other empire sent it (below).
   4. If this empire declared war, `OathBreaker` applies: `Standard`
      (flag `0x20`) or `Justified` (`0x10`), rolled and applied
      through `0x5b1fa0` (this empire first). The flag is gone the turn
      after, so it is paid once.
   5. War losses: troops x 2, hulls x 1, population x 4, planet value x
      0.01 and planets x 4 (`WarLossValues`), summed; when above 0 its
      square root, times `VictimMult` 1.5, raises the side's casus belli
      (lowers it when not at war, or when the side's border policy,
      `+0x30`, is 3, a holy war), and times `EnemyOfEnemyMult` becomes `DiploPts`
      between the other empire and every empire at war with this one
      (`0x5bdd60`) that it is in contact with. Before the war, the same losses times the
      `MeansWar` column add to the "means war" count. See pass 47.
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

## Pass 45: messages and declaring war

### Messages

Each `ForeignRelations` row is a kind of message (`tDiplomaticMessage`,
vtable `0x918174`, and its subclasses; the row is slot 10). `0x5b5a10`
builds one from an order by its row: 1 to 13 are pronouncements
(`tPronouncementMessage`, vtable `0x917e28`), 14 is `tDeclareWarMessage`
(`0x917804`), 16 on are proposals (`tQuidProQuoMessage`, `0x9170ac`).
Fields: `+4` emphasis (`EmphasisModifiers` row, 3 `State` by default),
`+8` sender, `+9` receiver, `+0xc` the AI's interest (its `LottryWt` when
its checks pass), `+0x10` status, `+0x14` the reply's emphasis, then four
modifier lists, each rolled by slot 0 from the row's columns: `OfferMods`
(`+0x18`), `ReceiveMods` (`+0x24`), `AcceptMods` (`+0x30`),
`OngoingMods` (`+0x3c`). `+0x48` is a counter-offer, `+0x4c` (declaring
war) whether the sender had cause. Every message is made with status 8 and
reply emphasis 7 (`0x5b5920`, which all the constructors call), so 8 means
"new", not "pronounced" (8.4).

Rolling a modifier (`0x418560`): `TAG op= value` or `TAG op= (low:high)`;
an operator other than `+ - * / < >` reads as `=`. A range is scaled by
ten to the power of the decimals written, rolled with
`rng_range(low, high)` (so the high end is never rolled: `(4:9)` gives 4
to 8) and scaled back. An item that does not parse is skipped. A tag
longer than 8 characters keeps its first 8 (`CRDipGone` is `CRDipGon`).

Order 90 (`0x5be2b0` sends it) carries the message; the relation puts it
in the receiver's side list (`+0x5c`) and records the kind on the
sender's (`+0x64`). Order 88 sets a read message's status and reply
emphasis; order 89 attaches a counter-offer and sets status 3.

### Reading messages

In each side's turn (step 3 above), for every message in its list, in
order:

1. Slot 1. For a pronouncement: while the status is 8, each `OfferMods`
   item applies, `DiploPts` to the relation (`0x5b1fa0`) and the rest to
   the sender's side (`0x5b4b50`); the sender's side `+0x24` becomes -1.
   A declaration of war then flags the sender's side (`0x10` with cause,
   `0x20` without) and starts the war (`0x5b34a0`).
2. With status 8, every core reaction of the receiver's side drops 10,
   the proposal counter for that kind of message goes back to 0, and the
   local player hears of a broken trade agreement (row 9), broken treaty
   (10) or declaration of war (14). With status 0, 3 or 4 the local
   player hears that an offer was declined, countered or accepted.
3. Slot 2: with status 8, each `ReceiveMods` item applies to the
   receiver's side through `0x5b4b50` directly, so a `DiploPts` among
   them does nothing; otherwise reply emphasis 0, 5 and 6 set flags
   `0x100`, `0x200` and `0x400` on the receiver's side. The marking is
   inside the loop over `ReceiveMods` (`0x5b7ae0`), so an answer about a
   kind that has none (trade agreements, exchanges) marks nothing. A
   pronouncement's status then becomes 6 (`0x5c7df0`); a proposal's stays 8.
4. The message moves to the side's read list (`+0x50`).

`0x5b34a0`, war: stance 3, the war counter 0, agreements (`+0x38`) and
the treaty (`+0x30`) dropped, flags 4 and 8 of both sides cleared, and
turns of enforced peace 0. If there was a message at `+0x2c`, it is
dropped and `0x5befa0` applies `MoralOutrage` `EndEnforcedPeace` (row 0,
scale 1, halved with cause) to the declarer's relations with every
empire, by Senate membership. The chance passed is the constant 1 (not a
game setting): `0x5befa0` needs no roll at 100 or more, otherwise a roll
of 1 to 100 at most the chance, so a 1 in 100 roll (plan 9.9). The peace
at `+0x2c` is itself dropped by every relation turn (`0x5b2420`) once the
enforced peace is over and the stance is not war, so only a war declared
during an enforced peace costs this. Ported in
`diplomacy::end_enforced_peace` (`start_war` says whether a peace was
held). `0x5befa0` itself (`diplomacy::moral_outrage`): for each relation of the culprit's with
contact, the row's `Senate` column when both empires sit in the senate
(`0x5c0c40` not -1), else `NonSenate` (`SenateBanned` is never picked
here), rolled, times the caller's scale, applied as the other empire's
view of the culprit (`0x5b1f60`). Taking an empire's last planet, its
capital, applies `CulturalGenocide` this way ([sitreps.md](sitreps.md)).

### Modifiers on a side

`0x5b1fa0` hands anything but `DiploPts`, `EnfPeace` and `TradeAmt` to
the side of the empire it is applied for. `0x5b4b50` counts only `+=`:
`CRTreaty`, `CRPeaceT`, `CRTradeM`, `CRExchng`, `CRDipGon`, `CRLarges`
and `BaseCore` add the value; `MeansWar` adds it and stops at 0;
`CasusBel` is damped like `DiploPts` (gains times the side's empire's
`PositvCB`) and held to -200 to 200, and is logged. Anything else is only
logged.

### The AI's side (later passes)

Slot 6 is the AI's interest in sending a message: for a proposal
(`0x5b74e0`) a roll of 1 to 100 plus the attitude (slot 5) plus some of
the AI's modifiers, against `AskingCheck`; for a declaration of war
(`0x5c8f50`) checks against the `DeclareWarChecks` rows using the
receiver's casus belli, the stance and the "means war" count, where a
failed check applies its `FailMods`. Slot 11 (`0x5b78d0`) is the reply:
two rolls of 1 to 4 less 2 give a number 0 to 6; how far it is from the
message's emphasis picks a `MissedByModifier` row that scales the
emphasis's `EmphasisModifiers` value (both are 0, below);
a roll of 1 to 100 plus that plus
slot 5 is compared with `MaxRefuse` (refuse, 0), `MaxNoAns` (no answer,
1), `MaxStall` (stall, 2) and `MaxCounter` (counter, 3), and above that
the offer is accepted (4).

**The emphasis never counts (8.4).** `ForeignRelations.txt` has the headings
of these two tables (`BaseValue`, `CRmult`) on the `RowHeadingsStart` line and
nothing on the `ColumnHeadingsStart` line. The reader counts a table's columns
from the second line only (`0x6f5670`), so both have none, and looking up a
cell (`0x6f63b0`) of column 0 finds nothing. The loader (`0x5bf110`, at
`0x5bfce3` and `0x5bfd3d`) then stores nothing: the seven multipliers at
`+0xb50` stay 0 as they were made (`0x6f3af0`), and the emphasis's part of the
roll is always 0. This is not the shift of `SpyNames.txt`
([`spies.md`](spies.md)), whose table has a column: the text after
`RowHeadingsStart` is a row 0 here as well, but no row is ever read. No other
shipped table lacks its column headings. The port read them until 8.4, so its
computer empires minded how an offer was worded. The reply's own emphasis
still goes by how far the two rolls were from the message's.

The AI's turn `0x6210b0` builds its possible
messages (`0x5b6070`) and picks one by lottery.

### What the port does

`Command::SendMessage` (order 90); the receiver reads it in the same
turn's diplomacy step, as above. Its four modifier lists are rolled as
the order is carried out, from a diplomacy stream of its own (9.51): the
original rolls them as it makes the message (slot 0, `0x5b5f20`, called
right after each constructor), also for a kept promise about a third
empire (`0x5bb1d0`). The answer's own rolls (slot 11) are drawn when the
AI answers, in both. Ranges are scaled by the decimals of the values, not of the text.
`TradeAmt`, the notices and the moral outrage of ending enforced peace
are not ported.

## Pass 46: proposals, answers and treaties

### Where a proposal goes

A pronouncement's slot 2 (`0x5c7df0`, shared by every pronouncement)
sets its status to 6 once read. Proposals keep theirs, 8, until they are
answered; any status above 6 counts as unanswered when answers are settled.

The port gave a new proposal a status of its own, 7, until 8.4, and so
left out what reading one does: the 10 off each of the reader's core
reactions, the kind's `OfferMods` and `ReceiveMods` (30 off `CRPeaceT` or
`CRTreaty`), the reset of the reader's own counter for that group, and
`PendingMessages`. The original's saves confirm it: in the 102 saves looked
through, every unanswered proposal read has status 8 and none has 7, and
from one autosave to the next a reader of one treaty offer has `CRTreaty` 30
lower (the 10 off is climbed back the same turn) and its treaty counter
at 0.

Answers are settled right after the orders (`0x4ac530` calls
`0x5bea10`, which calls `0x5b1f10` on every relation): the relation's
change counter and both sides' casus belli change counters go back to 0,
then each side, the lower id's first, goes through its read list
(`0x5b5000`):

* its own message coming back (with no counter-offer): kept (`0x5b2b90`)
  when accepted and not lapsing, else dropped (pass 185 has what happens
  with one);
* the other's message: a status above 6 becomes 1 (no answer); slot 4
  runs (`0x5b5fb0`: when accepted, slot 3 applies its `AcceptMods`
  through `0x5b1fa0`, sender first, and a counter-offer's items change
  hands; the surrenders also make a tribute); then by status: refused (0)
  or accepted (4) or countered (3) go back to the sender's list to be
  read, stalled (2) waits in the receiver's own list to be read again
  (keeping its status until answered again), no answer (1) is dropped, a
  pronouncement that is done (6) is kept unless it lapses.

So an accepted proposal takes effect in three steps: the receiver reads
it (turn T), answers with order 88 (applied at the start of T+1), and the
answer is settled at once (`AcceptMods`: `DiploPts`, and for the peace
offers `EnfPeace`); the sender reads the answer in T+1's diplomacy step
(the local player hears it was accepted, declined or countered; an answer
with emphasis 0, 5 or 6 marks the sender's side `0x100`, `0x200` or
`0x400`), and at the start of T+2 keeps it.

Slot 19 says whether a message lapses once done: true for `Attaboy`,
`Warning`, `Threat`, `End Their Tribute`, `End Tribute`, `End All Trade
Agreements` and `End All Treaties` (`0x5b2fa0`), false for the others.

### A proposal nobody answers (row 8.4)

It lives for one turn: read in turn T's diplomacy, on the screen in turn T+1's
orders, and gone as those orders are settled, since a status above 6 becomes 1
(no answer) and that is deleted. Nothing is sent back, slot 4 (`0x5b5fb0`) does
nothing unless the status is 4, so not answering costs nothing beyond what
reading it cost. Looking at a message changes nothing either: the only order the
Foreign Office gives about a read message (88, or 89 for a counter-offer) is in
`0x433210`, the reply button's handler. Nor does it hold the sender back, which
waits as after any proposal it sent (`proposal_turns`).

Other empires often write several turns running, so an in-box that stays full
holds a new message each turn. In the long game's saves the Mochlamg's message
of turn 68 is praise (kind 1) and that of turn 69 a trade offer (kind 29).
Whether one comes is dice ([figures](../plans/unanswered-messages.md)).

### Messages waiting in a save (network protocol 130)

A message sent on turn T is read on turn T and settled as turn T+1's orders are,
so the save of turn T+1 holds it, and what a gift gives changes hands in the turn
played from that save. QA's save of turn 201 has Tegmine III given to the Kinokovi:
in the original the planet is theirs that same turn, before the battles, and as
a trade agreement stops no fight ("Attacks and relations") the giver's ships there
meet them in the Combat Scheduler. Until network protocol 129 the port read such
messages without their items, from a gift, a demand, an exchange or a counter-offer
(`original::message`), so nothing moved.

An order of the turn being played is in no save of the original (original-bugs.md,
217): a war declared before SAVE GAME is not declared once that save is loaded.

### Keeping a message (`0x5b2b90`)

| Kind | Kept as |
|---|---|
| Declaration of war (14) | `+0x1c`, if none is held |
| Other pronouncements (1 to 15) | the `+0x24` list |
| Peace (16 to 20) | `+0x2c`, replacing the last; the declaration of war is dropped |
| Anything else while a war is declared | dropped |
| Treaties (21 to 23) | `+0x30`, replacing the one in force |
| `Fullfill Full Obligation` (24) | dropped |
| Trade (25 to 30) | the `+0x38` list; an improvement (26, 30) improves the agreement it belongs to (slot 28) |
| Embassy, exchanges (0, 31 to 33) | dropped |

Each turn, during the drift (between the relation's two steps and the
casus belli's), every message kept and not lapsing applies its
`OngoingMods` through `0x5b1fa0`, sender first (slot 18): the
declaration of war, the peace, the treaty, the pronouncements, then the
trade agreements. The stance is treaty (1) when a treaty or a trade
agreement is held; only a treaty stops the fighting.

### The AI's answer (`0x620a70`)

At the start of its diplomacy turn the AI goes through the messages it
read: when it proposed the same treaty or trade agreement itself
(`+0x64`, 21 to 30), it accepts with emphasis 2; otherwise it takes the
reply roll (slot 11; pronouncements answer 6 there and get no order).
A refusal can turn into acceptance, and an acceptance into refusal, with
a chance of the two empires' rank difference (`0x6ba1b0`) times a game
setting, in 5000 (pass 185: the setting is the turn number). A
counter-offer needs exchange items (`0x5bcd40`, `0x6207e0`) and is sent
with order 89; with none to offer nothing is sent, so the message counts
as unanswered. Answers go out with order 88
(`0x5be400`).

The reply roll (`0x5b78d0`) and the value of a message (slot 5):

* peace (`0x5c9420`): (casus belli + 1) / 2 + `BaseCore` up to 60 + the
  governments' view + `CRPeaceT`, all from the receiver's side;
* treaties (`0x5c98a0`): (relation + casus belli) / 4 + the same +
  `CRTreaty`;
* trade (`0x5c9d30`): (relation + 1) / 2 + the same + `CRTradeM`;
* pronouncements (`0x5c7d70`): the attitude.

Two answers are fixed whatever the roll (the end of `0x5b78d0`): the New
Orions (slot 0) leave everything but a peace offer unanswered, and so does a
member of the senate to an empire the senate isolates. An unanswered proposal
is dropped and its sender hears nothing. In the long game's saves the New Orions
read 27 trade offers and answered none. The port let them accept until network
protocol 45, so computer empires traded with them.

### What the port does

`Command::SendMessage` sends `Attaboy`, `Warning`, declarations of war,
the peace offers and the treaties; `Command::ReplyMessage` answers a
read message by its index (refuse, no answer, stall, accept; counters
since pass 185). `diplomacy::settle_replies` runs right after the
orders. The AI answers in its orders (`ai::answer_messages`), from the
state at the start of the turn, which is when the original's AI has
read them; since pass 185 it also accepts a treaty it proposed itself,
uses the rank chance and counters.

A declaration of war marks the declarer until the next turn's orders, so
`OathBreaker` costs it relation once ("What a turn forgets"; the port charged
it every turn until row 8.4's offer-rate pass).

## Pass 47: war losses

Each side counts what the other empire cost it this turn (`+0x74` to
`+0x8c`), cleared in step 4 of the turn (`0x5bebf0` → `0x5b1be0` →
`0x5b4b00` on both sides, before the orders). Two functions add to it,
both taking the victim and the empire responsible, and doing nothing
when the two have not met (`0x5b3700`):

* `0x5becb0(victim, by, a, b, c, population)`: `+0x74` += a, `+0x78` +=
  b + c, `+0x80` += population;
* `0x5bed00(victim, by, value)`: `+0x88` += value when above 0, `+0x8c`
  += 1.

The callers:

| Where | What is recorded |
|---|---|
| Space combat results (`0x468970`) | For each empire that lost ships: the design hull points (`+0x80`) of the ships lost, summed, / 100, rounded, at least 1, into `+0x74`, against every empire on the other side. Planetary defense bases destroyed (`PlnShd01`, `MisBase1`, `BeamBase`, `SpaceBase`), counted, into `+0x78` |
| A planet taken (`0x6a2c40`, when it changes hands by conquest) | The planet's value (`+0x168`) and one planet |
| A planet's destruction (`0x6a27a0`) | Counts of the old owner's things there into `+0x78`, and its troops (`0x49f0f0` summed) into `+0x74` |
| A side's forces brought up to date after a round of a ground battle (`0x5952b0`; plan 9.45) | Units lost, militia too, into `+0x78`, against the other side's empire |
| A region's share of a bombardment (region slot 64, `0x6c0620`; plan 9.45) | Areas and buildings destroyed into `+0x78`, the people killed into `+0x80` |
| A region emptied when a planet's people are destroyed (region slot 73, `0x6c1810`; plan 9.45) | Its buildings and areas into `+0x78`, all its people into `+0x80` |

So the table's row names do not match what the game puts in each place:
ship hull points go in the `Troops` row. The diplomacy step weighs them
as step 5 of the side turn above, in this order: the war score
(`+0x38`, last turn's kept at `+0x40`) is the sum; its square root, times
`VictimMult`, goes to the casus belli through `0x5b4b50` (so damped and
multiplied by `PositvCB` like any other), negated (`0x6f4380`) when the
stance is not war or the side's border policy is 3 (`0x5b46e5`; below); the root times `EnemyOfEnemyMult` is `DiploPts`
(source `EnemEnem`) through `0x5b1fa0` between the empire responsible
and each empire in `0x5bdd60`'s list for this one other than it, in
contact with it. The "means war" part truncates each product but
rounds the planets'.

### What the port does

`Diplomacy::record_loss` adds to the victim's side; settling answers
after the orders clears them (the port's equivalent of step 4). Space
combat records the hull points of ships lost; a ground battle that takes
a planet records one planet and its value to the old owner (pass 108,
the one its last economy turn left, as in the original:
`planet_value::Valuer::kept`, since network protocol 160). The side turn
weighs them as above, with `0x5bdd60` read as the empires at war with
the victim. Bases lost in space combat, a planet destroyed (`0x6a27a0`),
bombardment and units lost in ground battles count too (plan 9.45).
Last turn's score is kept (`Side::last_war_score`, plan 9.9); nothing
found reads it.

### A holy war (re-audit U-10, item 1)

The side's `+0x30` that turns the losses round is its border policy, and
3 is the value `MilitaryAI.txt` `AdvantageNeeded` calls `Holy War` (the
comment over `DefaultBorderPolicy` lists only 0 to 2). In a war, losses
normally raise the victim's casus belli, towards wanting peace; in a holy
war they lower it, towards "demand extermination".

What sets it, from every reference to the field and its accessors:

* the side's constructor (`0x5b5500`) writes 1;
* `0x5be0b0` writes 0 to 3 and refuses anything else. Its only caller is
  order 32 (`0x674c30`), which has two builders: `0x637ce0`, called only by
  the military AI's border policy step (`0x6378f0`), and `0x4616d0`, the
  Victory screen's Rules of Engagement, which offers a person 0 to 2.

So 3 comes from that step alone: at war the default is 2, and a computer
empire at 2 draws "raise" with weight 7 + 2 - band, which is above 0 while
its casus belli band is 8 or lower. A person's empire takes the
stance's default or its own pick, never 3, so its losses are never turned round. A change of
stance starts the policy again from the default, and "lower" (weight
3 + band - 8) takes it back to 2 when the band is 6 or higher. Losses in
a holy war lower the band, so they keep it going.

The writers meant it: the comment over `WarLossValues` in
`BaseRelations.txt` (line 124) says the casus belli goes up at war, and
down when not at war or in a holy war. This is a policy towards one other
empire, not the empire-wide war stance of the same name (Peace and
Prosperity to Holy War, `EconUnrest`), and has nothing to do with religion.

The original's own saves agree (the long game's autosaves, turns 30 to
100): 315 of the 450 sides at war have policy 3. Between two turns at
the same policy with a war score above 100, the casus belli moved by +7.6
on average at total war (5 cases) and by -2.2 in a holy war (17 cases);
with no losses, by -1.8 and -0.6.

The port's military AI reached 3 already (`military_ai::border_policy`);
`war_losses` now reads it (`diplomacy::HOLY_WAR_FRONT`).

## Pass 48: trade agreements

Kinds 25 to 30: `TA: Economic`, `Improve TA: Economic`, `TA:
Intelligence`, `TA: Open Border : Trade`, `TA: Research`, `Improve TA:
Research`. Each has a size (`+0x4c`, unsigned) and a value (`+0x50`,
fixed point, -1 to 1): what share of its size it pays.

**Size** (slot 26, `0x5c9d90`, from the constructor `0x5ca230` with
the sender and receiver; column 0 for economic, 1 for research, in the
`TradeAgreementValues` block at rules `+0xa70`, `0x40` bytes a column):
`BaseValue`, plus `SameSpecies` when the two species families match
(empire slot 93, `+0x80`), plus `SameGovSeries` when the governments'
series match (slot 97, the table at `0x9283c0`), plus `ShareSystem` x
the number of systems in the receiver's star set `+0x35c` where the
sender has a presence (star slot 29; counted to 2) and `OneJumpAway` x
the same for the set `+0x39c` (counted to 4). That times the smaller of
the two empires' gross products (slot 37, `+0x34`; research points,
slot 207, `+0x110`, for research), divided by `MinimumMaxValue` and
rounded up (`0x6f3bb0`), times `MinimumMaxValue`. The value starts at
`StartingValue`.

**The star sets.** An empire keeps six sets of stars in a row from
`+0x35c`, `0x10` bytes each, and every save holds them. Each has an add, a
remove and a read slot (empire slots 183 to 200). Two are the ones above:

* `+0x35c` (slots 183 to 185), **systems it shares**. When an empire gets
  its first planet at a star (system slot 74, `0x6d9d60`, its count of
  planets becoming 1), star slot 38 (`0x6d5860`) adds the star to its set
  and to that of every other empire with planets there. Two ways of taking
  a planet skip the call: loading a save, and the capital of an empire that
  breaks away (`0x675c00`; a new game's homes get the call from the
  function that makes them, `0x4062d0`). A planet that changes hands leaves its old owner first
  (`0x6a2c40`), so taking a system's only planet shares nothing. Nothing
  calls the remove slot (184): a star stays when either empire leaves.
* `+0x39c` (slots 195 to 197), **stars one jump away**. Empire slot 9
  (`0x672960`) empties it every turn, and each system's turn (`0x6db9c0`,
  the pass that marks who has been seen) adds every star one link from the
  empire's planets where another empire in slots 0 to 31 has planets.
  Wormholes count (`tWormHole` slot 15, `0x6dd870`, returns 0); off-road
  links do not (`0x6dd780` returns 1). So it goes by who owned what at the
  start of the last turn.

Of the others, `+0x36c` and `+0x37c` are the threatened and border stars
(`ai.md`), `+0x38c` is added to by star slot 50 (`0x6d6e50`), and `+0x3ac`
holds the `+0x39c` stars whose lanes are not all enclosed (star slot 37).

The sender's presence (star slot 29, `0x6d7920`) is any system object of
its own there. Those exist for its regions as well as its planets: the
long game's saves hold 421 systems with no planet, each with regions of the
empire's.

Checked against the saves of the long game (71 saves) and three shorter
runs: working `+0x35c` on from one save to the next matches 944 of 944
empire turns, and `+0x39c` from the owners one save earlier 943 of 943.

**Kept** (`0x5b2b90`, see pass 46): an agreement of a kind already held
(an improvement counting as the kind it improves) goes to that one
(slot 28, `0x5ca080`): when larger, the held one takes the new size, and
its value becomes (new size - old size) x `StartingValue` (the economic
column when the held one is `TA: Economic`, else the research column)
plus old size x old value, over the new size. Otherwise it joins the
list.

**Each turn** (slot 18, in the relation's turn with the other kept
messages): its `OngoingMods` (`0x5b7ba0`), then (`0x5ca150`) the value
moves by `trunc((relation / 2 + rng(1..200) + 25) / 60) / 100` and is
held within -1 and 1. Then:

* Economic (`0x5ca330`): `pay = trunc(value x size)`, times the
  relation's trade multiplier (`+0x170`, set to 1 every turn by
  `0x5b1be0`) when not 0. For the receiver, then the sender: `pay` plus
  its `TradeAmt` sum (`0x418260`), times its `TradeAmt` product
  (`0x418440`) when above 0, goes to empire slot 303 (`+0x334`). Empire
  slot 78 puts `+0x334` into the treasury at the next turn's start (with
  the budget categories) and clears it. When both gross products are
  above 0, `DiploPts` of `rng(1, pay x 500 / smaller gross product + 2)`
  from the sender to the receiver, source at rules `+0x640`.
* Research (`0x5ca810`): `pay = min(trunc(value x size), smaller
  research points)`. Below 0 it comes out of both empires' `+0x334`;
  above 0 both get it as research points (slot 307: `+0x110` and
  `+0x13c`), and `DiploPts` is `pay x 50 / smaller research + 1`,
  otherwise 1, from the receiver to the sender.
* Intelligence (`0x5ca6f0`) and open borders (`0x5ca150`): see "What
  intelligence and open borders do" below.

### What the port does

`SendMessage` takes kinds 25 to 30; the size is worked out when the
order is applied. The two star sets are `Empire::shared_stars` and
`Empire::near_stars` (`trade_stars.rs`), read from an original save when
one is loaded. Of the agreements proposed between two of the original's
saves, 121 of 121 have the save's size, 104 without the
sets (`trade_sizes` in `autosave_compare.rs`). The original spends `+0x110` in the
next turn's step after the orders (`0x4ac530` calls `0x55cf00`), after
slot 77 set it in the ageing and the diplomacy step added to it, so these
points (and the senate's trade's, slot 307) reach the fields. The port does
the same (`GameState::spend_research`, plan 9.65).
`MinTradeAmt` and `ImprovementReq` are read by the AI, not ported.

### What intelligence and open borders do (plan 9.44)

**Intelligence (27) shares exploration.** Its slot 18 (`0x5ca6f0`) is one
call, `0x403f80(sender, receiver, 1)`, the routine a breakaway empire gets
its parent's map from ([breakaway.md](breakaway.md)). It walks every star
and reads both empires' exploration levels (star slot 51). Where the sender
has none (-1) and the receiver has 2, the sender explores the star (slot
52, with the flag that posts `ExpEntireSystem` at 0); otherwise the same
the other way. So each turn both know every system either has explored, with
all that exploring gives: a surface scan of the planets, the lanes, and any
specials found there. Planets seen in full, ships and technologies are not
shared. Unlike its siblings the slot calls neither `0x5b7ba0` nor
`0x5ca150`: no `OngoingMods`, no dice, and its value never moves from
`StartingValue`. The relations run in order, so stars learnt from one
partner pass on to the next in the same turn when that pair comes later.

**Open border (28) is only a trade multiplier.** Its slot 18 is `0x5ca150`
itself: `OngoingMods`, which the shipped rules give `TradeAmt*=1.3`, and the
value's move, which nothing pays by. The name promises passage, but every
reader of the kept agreements (relation `+0x38`) was checked and none asks
for kind 28 except the offer's own check that it is not held already
(`0x5ca9e0`). The rest count any agreement alike: stance 1, and the
interface's trade icon (`0x42f1d0`, `0x42f350`).

**Where the multiplier reaches.** `+0x170` has two readers: the economic
agreement's payment (`0x5ca330`) and the planets' port trade (`0x69e7f0`,
through `0x5be700`). It is set back to 1 twice: at the start of the
relation's turn (`0x5b2420`) and in step 4 of the turn, before the orders
(`0x4ac0a0` to `0x5bebf0` to `0x5b1be0`, which also clears the losses).
Planets trade in step 14, before the relations' turns (`0x4ac190`), so
port trade always reads 1: sanctions, embargoes and open borders do not
touch it (original-bugs 99). In the relation's turn agreements run in the
order they were made, so an open border raises an economic agreement only
when it is the older of the two. The computer offers one only when an
economic agreement is held, so its own never raise anything
(original-bugs 98). In games of 1.3 what is in force multiplies both since
protocol 169 (`Relation::trade_share`, plan 10.21).

**The port.** `diplomacy::ongoing` hands an intelligence agreement's pair to
the state, which calls `Fog::share` after the relations' turns, in their
order; before, it drew a roll and moved the value like the others, and
shared nothing. `Diplomacy::reset_trade` runs at the start of
`GameState::advance`; before, last turn's multiplier was still there when
planets traded. Open borders already did what the original's do.

## Pass 49: sanctions, embargoes and ending agreements

The message kinds, by `ForeignRelations` row: 0 `EstablishEmbassy`, 1
`Attaboy`, 2 `Warning`, 3 `Threat`, 4 `End Their Tribute to Us`, 5 `End
Tribute`, 6 `Impose Sanctions`, 7 `Increase Sanctions to Embargo`, 8
`Impose Embargo`, 9 `End All Trade Agreements`, 10 `End All Treaties`, 11
`Ending Your Embargo`, 12 `Ease Your Embargo`, 13 `Ending Your
Sanctions`, 14 `Declare War`, 15 `Pay Tribute`, 16 to 20 peace, 21 to 23
treaties, 24 `Fullfill Full Obligation`, 25 to 30 trade, 31 `Gift`, 32
`Demand`, 33 `Exhange Items`.

Slot 1 of each, when the receiver reads it (the sender's side is
`param_3`):

| Kind | Slot 1 | Effect on the sender's side flags and the relation |
|---|---|---|
| 6 | `0x5c86b0` | flag 1 (sanctions) |
| 7 | `0x5c8790` | clear 1, set 2 (embargo); the sender's kept kind 6 go (`0x5b2db0(kind, sender)`); a new kind 8 from the sender, its lists rolled, is kept (`0x5b2d80`) |
| 8 | `0x5c88e0` | clear 1, set 2 |
| 9 | `0x5c8da0` | trade agreements dropped (`0x5b35a0`); flag `0x10` (with cause) or `0x20`, so `OathBreaker` applies every turn as for a declaration of war |
| 10 | `0x5c8ec0` | the treaty (`0x5b35f0`) and trade agreements dropped; flag `0x10` or `0x20` |
| 11 | `0x5c8b30` | clear 1 and 2; the sender's kept kind 8 go |
| 12 | `0x5c8a30` | set 1, clear 2; the sender's kept kind 8 go; a new kind 6 is kept |
| 13 | `0x5c8990` | clear 1; the sender's kept kind 6 go |

**`Increase Sanctions to Embargo` has `Impose Embargo`'s modifiers.** Both
places that make one (`0x5b6326`, `0x5c7f66`) make an `Impose Embargo`, roll
its lists (slot 0, `0x5b6346`, `0x5c7f84`) and only then give it its own
class. Slot 0 asks slot 10 for the row and still gets 8. So the row's own
`OfferMods` to `OngoingMods` are never used, though its checks and weight
are: each core reaction falls by 70, not 30, and the casus belli by 31 to 100,
not 16 to 50. No other kind is made this way. The long game's saves show it:
those sent on turns 90 and 91 carry -70, and a casus belli of -92 and -82.
The port does the same since network protocol 46. In games of 1.3 it
has its own row's since protocol 169.

Slot 19 (lapses once done): 1 to 5, 9, 10 and 12; the rest are kept,
including 7, 11 and 13, whose `OngoingMods` keep applying.

The flags count, at the end of each relation's turn, into the other
empire's counters (slot 308: `+0x5c8` at war, `+0x5cc` embargoed,
`+0x5d0` sanctioned; `0x67d2b0`, called from the relation's turn
`0x5b2420` in contact, after the drift, for both empires: at war, and the
other side's flags 2 and 1), and slot 9 (`0x672960`) clears them after
the computer players' orders. Slot 309 (`+0x5c8`) is the AI's number of
wars; the interface reads the rest. Ported as `Diplomacy::counters`
(plan 9.9). What sanctions do
comes from their `OngoingMods`: shipped, `TradeAmt*=0.6` for sanctions
and `*=0.1` for an embargo (and for `Increase Sanctions to Embargo`,
which is kept beside the embargo it makes, so 0.01 together). `0x5b1fa0`
multiplies the relation's trade multiplier (`+0x170`) by a `TradeAmt
*=`; the relation's turn (`0x5b2420`) first sets it to 1, and kept
pronouncements run before trade agreements, so it applies to the same
turn's payments.

Tribute (4, 5 and 15): `Pay Tribute` (slot 1) gives the receiver
`DiploPts` of (200 - relation) / 2 with the sender and sets the sender's
flag 4; slot 2 raises the receiver's casus belli by (200 - casus belli)
/ 2 and sets its flag 8; each turn (slot 18) the payer's `+0x340` and
the receiver's `+0x33c` grow by the amount at `+0x50`. `End Their
Tribute` clears the sender's 8 and the receiver's 4 and drops the
receiver's kept tribute; `End Tribute` the reverse. See "Tribute (9.5)"
below for the amount and where the two totals go.

### Tribute (9.5)

Traced again for row 9.5 (2026-12-21); this corrects the earlier note
that tribute moves no money.

* **The amount** (`+0x50`, saved with the message by slots 24 and 25,
  `0x60ea60`, `0x60ecb0`). The pronouncement factory `0x5c7e10` takes it
  as an argument. The AI's own pronouncements (`0x6210b0`) pass 0. A kept
  promise (`0x5baae0`) passes `0x5baba0`: the item's worth to the
  message's sender (`+4`) over 18. The promise is worth 18 times the
  tribute to the giver and 12 times to the taker (pass 184), so an
  offered tribute pays in full and an asked-for one two thirds
  ([original-bugs.md](../original-bugs.md), 93).
* **Surrenders.** Slot 4 of an accepted conditional surrender (19,
  `0x5c9630`) or unconditional one (20, `0x5c97d0`), as its receiver
  reads it, makes a `Pay Tribute` from the sender to the receiver of
  the sender's taxes (slot 33) times `rng(2..7)` / 200 (conditional) or
  `rng(3..8)` / 100 (unconditional), on the game stream (`[0x9d8d94] +
  0xb0`), and keeps it at `+0x4c`; the surrender's slot 18 (`0x5c9600`,
  `0x5c97a0`) runs that tribute's slot 18 every turn. No flags are set.
* **Each turn** (slot 18, `0x5c93c0`; its slot 19 `0x5b9290` always
  answers 0) the sender's `+0x340` grows by the amount (slot 306,
  `0x67de50`) and the receiver's `+0x33c` (slot 305, `0x67de40`). Both
  are this turn's: slot 9 (`0x672960`) sets them to 0, and `0x4ac0a0` runs
  it for every empire in step 4 of each turn, before the orders (see
  "Meeting other empires"). Making the empire clears them too (`0x6714a0`).
* **The order in a turn.** Clear (step 4); pay item 7 as the adviser last
  set it (slot 78, after the orders); add this turn's tributes (slot 18, as
  the galaxy ages); save; then the adviser, as the next turn opens, makes
  the new amount item 7. So a save holds this turn's amount at `+0x340` and
  item 7 one turn behind: in the original's saves a tribute's first turn has
  the amount and item 7 at 0, and the turn after it ends the amount at 0 and
  item 7 still at the old one. It is paid once for each turn it was in force.
  Seen in 4 original games: 5 AU over 45 turns, 1,382 and 143 over 15, 795 over
  11, never more, and the same at the receiver. Until protocol 162 the port
  did not clear them, and these notes called them totals over the game
  ([plan](../plans/early-budget.md)).
* **Readers.** `+0x33c` (slot 299, `0x677ff0`) is income in the
  turns-until-broke count (slot 281, `0x677e40`), the adviser's income
  (`0x678050`, so the net of slot 282) and the ledger's Tribute received
  line; nothing puts it in the treasury. `+0x340` (slot 300) is the
  finance adviser's fixed item 7 (`0x61e6d0`) and part of the expense
  total (slot 347, `0x677b70`, so slot 348's net). The adviser sends item
  7 with order 59 (`0x61e5a0` through slot 270 `0x674aa0`; order 59 runs
  slot 279 `0x677a90`, which stores it at `+0xb8 + 28`), and the update
  after the orders (slot 78, `0x6777c0`) takes item 7 out of the
  treasury with items 8, 2, 4, 5, 1 and 9. So the payer pays the same
  amount every turn, and the receiver gets nothing
  ([original-bugs.md](../original-bugs.md), 92).

### What the port does

`SendMessage` takes kinds 4 to 13 and 15 too. Their slot 1 and 2
effects, the multiplier and the lapsing are as above. `Threat` came in
pass 188, below.

Tribute (9.5): `Message::tribute` carries the amount (0 for a sent
pronouncement, `promised_tribute` for a kept promise,
`surrender_tribute` when an accepted surrender is settled, on a
diplomacy stream of the turn). `ongoing` adds it each turn to the
payer's `Empire::tribute_paid` and the receiver's `tribute_received`
(`Gain`), both cleared just before (protocol 162). The finance adviser makes the one paid item 7 and sends
`Command::TributeBudget` when it changes (`Empire::tribute_item`);
`pay_budget_items` pays it; `cash_flow` counts item 7 and what is
received, and the adviser's net what is received. A save's figures
(`+0x33c`, `+0x340`), item 7 and each message's tribute are read in.

**In a game of 1.3** (plan row 10.7, protocol 148) the two figures and item 7
stay untouched. `GameState::tributes` lists the tributes kept between living
empires in contact; `tribute_item` and `tribute_received` add them up for the
ledger, `cash_flow` and the adviser, and `pay_budget_items` moves those the
turn opened with, from payer to receiver. A promise pays `whole_tribute`. War
drops a kept `Pay Tribute` (`end_tribute_at_war`): the original clears only
the flags 4 and 8, after which neither side can end it and it is paid on.

## Pass 50: gifts, demands and exchanges (notes)

Passes 182 to 185, at the end of this section, ported technologies,
planets and promised pronouncements as items and counter-offers, and
corrected some of these notes.

`Gift` (31, `tGiveGiftMessage`), `Demand` (32, `tDemandGiftMessage`) and
`Exhange Items` (33, `tQuidProQuoMessage`) carry up to three items from
each side: the sender's at `+0x4c`, the receiver's at `+0x58` (slot 28
picks the list for an empire). The item classes:

| Class | Slot 10 (hand over) | Slot 7 / 8 (value to the giver / taker) |
|---|---|---|
| `tMoneyExchangeItem` | nothing: returns 0 (`0x5b9500`) | nothing |
| `tTechnologyExchangeItem` | `0x5b3450` (a report), then a project at state 3, so the taker knows it at once (`0x55d3c0(taker, tech, 3, 1)`); the five Antaran `rX01` to `rX05` technologies also call `0x464ba0` | 0 when the empire already knows it (`0x55be00`) |
| `tPlanetExchangeItem` | `0x5b3410` (goodwill, not a report: "Lasting goodwill"), then the planet's slot 139 gives it to the taker | the planet's value to the empire (planet slot 282), plus 3 times its slot 279 when that is above 200 for the owner, doubled when most people there are the owner's own (pass 183) |
| `tPronouncementExchangeItem`, `tThirdPartyPronouncementExchangeItem` | keep the promised message | |

So money offered in a trade or gift never moves.

* Slots 29 and 30 sum what an empire gives and gets, by the items' slots
  5 and 6.
* A gift, read (slot 2): `DiploPts` of round(2000 × what the receiver
  gets / the receiver's slot 37) plus the receiver's `CRLarges`, if
  above 0, to the receiver's view of the sender (through `0x5b1fa0`);
  `CRLarges` of -2 times that on the receiver's own side through `0x5b4b50`
  (not the giver's, as read until 2026-12-24). The side's turn then takes what
  is below -200 off the receiver's casus belli, so a large gift brings it to
  -200 at once: Voross IV given to the Devin on KLACKON's turn 200 leaves their
  `CRLarges` at -664 and their casus belli at -200 in the save of turn 201, in
  all of the original's runs, and the player's side untouched.
  Slot 4 hands the items over.
* A demand: slot 26 sets `+0x64` to how much of the receiver's slot 37
  the demand is (100 when 400 × the value is above 100 × slot 37);
  reading it (slot 1) costs `DiploPts` of `-(+0x64)`; accepted (slot 4,
  status 4), the receiver's items go to the sender.
* An exchange, accepted (slot 4): both lists change hands.
* A counter-offer come back to the empire that made the first offer
  (`+0x48` set): slot 7 (`0x5bd5c0`, called from `0x620a70`) accepts
  (returns 10; corrected in pass 185) when a roll of 1 to 100 plus the
  message's base value (slot 5) is above the kind's `MaxCounter`, or when
  what the empire gives
  is no more than what it gets times (`MinTradeAmt` + 10) / 100, by the
  band of the relation (`0x5bd6b0`, at `+0xaf0` of the rules). It is the
  only place that weighs the items in an answer; a first offer gets the
  reply roll.

Porting them needs the planets' value to an empire (planet slots 279 and
282), the hand-over of a planet with its regions, and items in
`SendMessage`; they wait for the AI (5.8), which is the main user.

### Pass 109: how the AI fills them (notes only)

The builder's list 5 (`0x5b6070`, after the trade agreements, when
nothing was found and the other's exchange counter `+0x12` is above two
dice of ten) makes up to three empty messages: a gift (`0x9171bc`) when
the other's view has flag `0x400` or the exchange counter is set
(`0x5bce00`), a demand (`0x917138`, `0x5b7850` with kind 32) and an
exchange (`0x9170b4`, kind 33, only below stance 3). Their interest
(slot 6): a gift's is 0, so it is never drawn there; a demand's
(`0x5bd2a0`) is its `LottryWt` (rules `+0x81c`) when, over the empires
in contact with both that are at war (state 3) with both, this empire's
summed war losses beat the other's both this turn (`+0x38`) and the last
(`+0x40`) and a roll of 1 to 100 is below half of last turn's gap; an exchange's is the usual roll (`0x5b74e0`).

The items are added in the pick (`0x6210b0`) once a message is drawn:

* **Demand** (32): the other's candidate items (`0x5bcd40` with 0) go in
  a weighted list (`0x6207e0`: items whose value to the taker, slot 5,
  is in `(0, 0x7fffffff)`, weight slot 9); up to three are drawn
  (`0x6209b0`) while the demand's value stays below `slot 37 × rng(1,
  21) / 400` of the other.
* **Exchange** (33): both sides' candidates; one item of the other's,
  a second at 1 in 3 and a third at 1 in 3 again; then this empire's own
  items to balance against `(gravitation[stance] + 10) / 100`. An
  exchange with nothing asked is dropped.
* **Gift** (31): only from the flag-`0x400` branch (a roll of 100 or
  more): one of this empire's technologies (`0x5b9cb0`), with the
  message's emphasis forced to `0x32`.

The candidates (`0x5bcd40`) are four lists:

1. Planets (`0x5b9630`): the giver's planets other than its capital,
   with fewer than 4 (slot `0x2c4`) of something when offered; their
   value to each side is planet slot `0x468` for the empire.
2. Technologies (`0x5b9cb0`): those the taker does not know
   (`0x55be00`), valued from the two empires' research costs
   (`0x55b230`, `0x55b4b0`) times 0.3 and 0.05, doubled when the field
   is not shared (`+0x1e8`), scaled 1, 0.9 or 0.75 by race and species
   match, and by the taker's progress.
3. Pronouncements (`0x5babd0`): sanctions, embargoes and tribute
   (classes 11 to 13, 15, 4) by the relation and the power ranks.
4. Third-party pronouncements (`0x5bb350`): kinds 6 and 7 against
   empires both are in contact with, gated by `+0x930` to `+0x964`.

### Gifts, demands and exchanges of technologies (pass 182)

**Who sends them.** `ForeignRelations` leaves `LottryWt` blank for all
three kinds. Computer empires do send exchanges all the same: 13 in 2,188
pair-turns of the original's saves (turns 31 to 100). The rules' loader skips
the store when the cell lookup gives nothing (`0x5bfb1b` to `0x5bfb30`) and the
row's setup (`0x5c05d0`) never sets the field, so the weight is probably what
was left in memory (inferred; its value was not read). The port lists an
exchange at weight 1 (`foreign_ai::list_weight`). A gift's interest is always 0
and a demand needs a relation and a casus belli of exactly 200, so list 5
yields neither in the shipped game. A computer empire gives only from the
flag-`0x400` branch of `0x6210b0`: at a roll of 100 or more, one of its
technologies, each as likely as the next, goes into the pronouncements'
list at weight 50 (`+0xc`, which an earlier note here took for the
emphasis). Only technologies whose first field the giver is at least 10
levels past count (the last argument of `0x5b9cb0`). Otherwise these
messages are a person's, and computer empires answer them.

**What a technology is worth** (`0x5b9cb0`). To each empire, 0.3 of what
its project costs (`0x55b230`: the project's own cost, or `0x55b2b0`'s
when it has none) and 0.05 of what the first field level it needs costs
(`0x55b4b0`), by that empire's own copy of the requirement. Then:

* the giver's part times (level + 1) / (needed + 1), while its own field
  is below what the technology needs;
* the taker's part doubled when the technology is not in its tree (its
  bit of `+0x1e8`);
* both times 1 for the same race (slots 93 and 94), 0.90 for the same
  species only, else 0.75.

A technology whose first requirement is not a field, as the Antaran ones'
is not, is left out. The item's weight in a draw is the number of
technologies the giver knows, times 5 when it is the sender's and 10 when
it is asked for, plus `value x weight / 10` for the sender's research goal
([`ai.md`](ai.md)) when it is asked for. `+4` holds the worth to the
message's sender and `+8` to its receiver, whoever gives the item.

**How warmly it is taken** (slot 5, `0x5bccc0`): (relation + 1) / 2 +
`BaseCore` up to 60 + governments + `CRExchng`, an exchange 100 lower
(`0x5bd490`). The answer is the usual roll: it does not look at the items.
A demand is refused below 121 and accepted above 166, an exchange refused
up to 30 and accepted above 60. A computer answers no gift (slot 11 gives
6); a person can ("A gift received", below).

**An exchange a computer empire proposes.** Both sides' goods are all four
lists of `0x5bcd40`: planets, technologies, promises and those about a third
empire (`0x6207e0` puts all four in the draw). So computers trade planets with
each other: in the original's new games of 9 empires most planets that change
owner in peace go this way, a turn after the exchange was sent. Until network
protocol 114 the port drew technologies only (`PastRules::technologies_only_traded`).
A technology's weight in the draw is 5 (offered) or 10 (asked for) for every
technology *on the list*, those the taker lacks, plus the goal's share. The
port took all the giver knows, many times too much, which left planets no
chance. A saved message keeps each item's weight as its third number: over 503
exchanges of 13 original games 987 of 990 technology weights and all 14 of
planets are the port's, and played with many dice the port expects 13.4
exchanges with a planet where the original made 13.
A planet drawn counts by its plain worth (slot 282) to its owner, whoever asks.
A promise asked for weighs as one offered, but for tribute (places behind less
the limit, not squared) and the end of the other's tribute (1000 times those
paid over the giver's gross product). It asks for one item,
goes on to a second at 1 in 3 and from there to a third at 1 in 3. Then it
draws its own until they are worth `MinTradeAmt` percent of those to it,
by the band of the relation (158 for `Feud` down the table), or up to 10
more. An item past that is thrown away. One that lands inside ends the
search without being counted, so when it is the first the count is 0 and
the exchange is dropped (original-bugs.md, 58).

**When they change hands** (slot 4, right after the next orders): a gift's
items always, a demand's and an exchange's when accepted. The taker knows
the technology at once. Before that a gift or a demand earns its giver
lasting goodwill ("Lasting goodwill", below). A demand means to cost relation by its size, and always finds a size
of 0 (57).

**In the port**: `exchange.rs`, `Message::items`, the `SendOffer` order
(code 74) and `settle_replies`, which returns what moves. A person gives
or demands one technology at a time on the diplomacy screen: New Exchange
lists the messages, and pressed again the technologies (since pass 186 an
exchange can be put together there, see [`ui-layouts.md`](ui-layouts.md)).

### Planets as items (pass 183)

**Which planets** (`0x5b9630`). All of the giver's but its capital. The
sender never offers one with a region in revolt (`+0x14c` of 4), but can
ask for one. The weight in a computer empire's draw: with `n` regions and
`s` = 13 - n,

* asked for: `s` (doubled when most people there are of the owner's own
  race, halved when of another species) times the asker's presence in the
  system over the owner's, cut to a whole number (star slot 32, `0x6d54a0`:
  a running figure, 5 more for an empire with over half the system's people,
  50 at most). So nobody asks for a planet where it has no presence. Star
  slot 31 (`0x6d5560`) adds to the figure (star `+0x6c`, saved), 60 at most:
  2 for the first fleet of all there (`0x6d7a40`, `+0x64`), 1 for a planet
  gained and 3 more for the first colony of all founded there (`+0x65`),
  1 less for one lost (`0x6a2c40`), and at each star's turn (`0x6d4bf0`) 10
  times the people of each planet to its owner, before that turn's new
  colonies count. Homes start at 60. In the port: `presence.rs`;
* its own: (value + 5) / 10 times `s`, halved when most people are of its
  species but another race, and 0 for its own people or a value above 200.

**What one is worth** (planet slot 282, `0x6a7a70`, for any empire):

* each region's worth (region slot 88, `0x6bd690`). A region of another
  species: (L² + (300 g - 2)² + (F + 1)² + M²) x gravity efficiency + its
  people, where `L` is the population limit of the people there, `g`
  `MaxGrowthRate` for their fertility with `mPopGrow`, `F` and `M` the food
  and minerals of a full farm and mine. For species 2 `M²` counts twice;
  for species 3 `M²` counts 1.5 times and `(F + 1)²` half. A region of the
  empire's own species is its people times 1.7, or 1.2 of another race, and
  nothing else (original-bugs.md, 61). An empty region goes as the
  empire's own, so it is worth nothing. The region's buildings' `Cost` is
  added up and then not used;
* the `Cost` of the planet's own buildings times `+0x28`, the owner's Heavy
  Foot of Government;
* (3 x gross product + 10 x (research + industry, colony `+0x100` and
  `+0x130`)) times a factor by the star lanes to the nearest system with a
  planet of the empire's (slot 330, `0x6a7dd0`; wormholes and off-road
  links do not count): 1.5 for the same system, 1.25 for the next, then
  1 - 0.1 for each lane past the second, 0.1 at least. The nearest system is
  the first where star slot 29 finds a system object of the empire's. One it
  lost stays in its list and counts too (the Devin at Hapi on turn 200, where
  every planet is another empire's).

The message's slot 26 then gives the owner 3 times the planet's value more
when that is above 200, and doubles the lot when most people there are the
owner's own. Asked for a planet, the receiver's side (item slot 8,
`0x5b9a60`) adds the 3 times to the sender's worth instead
(original-bugs.md, 62).

**Handing one over** (slot 139, `0x69d840`). Only while the giver still
owns it and every region is one of the two empires'. The planet leaves its
owner as a conquered one does (`0x6a2c40` with reason 0 and nobody taking
it: queues emptied, every ground force there broken up, forced labourers let
go, no longer a migration target), and the taker gets it as an heir does ([`breakaway.md`](breakaway.md)): a
full view, and the system explored. The people stay who they are.

**Lasting goodwill** (plan row 9.65, [plan](../plans/gift-goodwill.md)).
`0x5b3410` (a planet) and `0x5b3450` (a technology) post nothing to the
SitRep. They pick the side of the relation that is not the giver's (`+0xd0`
when the giver's id is the relation's `+4`, else `+0x40`), so the taker's view
of the giver, and add a `BaseCore` modifier to it through `0x5b4b50`, a plain
16-bit add to the side's `+4`:

* **a planet** (`0x5b5200`, tag `PlanGift`): `V` = the whole part of its
  people (slot 19) / its regions + its regions (`0x6a8da0`), less what is left
  of the last planet's: that one's `V` (side `+8`) minus the turns since
  (`+0xa`), when above 0. Then `+8` = `V` and `+0xa` = 0. So a second planet
  the same turn adds only the difference, and a poor one soon after a rich one
  costs goodwill. Each side's turn adds 1 to `+0xa` while `+8` is above 0
  (`0x5b3cc4`, after the proposal counters and before the inbox, in contact or
  not);
* **a technology** (`0x5b5320`, tag `TechGift`): 2 for each level the taker's
  field is below the technology's first requirement, or 1 when it is not below
  or the requirement is no field. Later requirements do not count.

`BaseCore` never fades and has no cap; those who read it count at most 60. The
goodwill comes before the thing changes hands (`0x5b960a`, `0x5b9c04`), and
nothing asks whether it then does: a planet the giver no longer owns and a
technology the taker knows by now earn it too. A gift (`0x5bcff0`) and an
accepted demand (`0x5bd240`) earn it. An exchange (`0x5bd550`) and a
counter-offer's items (`0x5bc8a0`) pass no relation, so they do not. No die is
drawn. Read in the exe, and confirmed by the original's saves of Voross IV
given on turn 200: the Devin's `BaseCore` is -6 on turn 201 and 3 on turn 202,
with `+8` = 9 and `+0xa` = 1, which then counts up a turn at a time.

In the port: `Side::planet_given`, `Side::technology_given`, `exchange::warm`.

**In the port**: `exchange::Goods`, `exchange::planets`,
`planet_value::worth_to` and `GameState::hand_over`. The worth to the
receiver is worked out when the message is sent; a given planet's is worked
out again when the gift is read, as `0x5bce20` does
(`exchange::revalue_gifts`). The computer empires' own draws take planets and promises too, since
network protocol 115. On the diplomacy screen all of the other empire's planets but
its capital are listed, seen or not ("The order of the lists"); in 1.3 only those found (`moo3_client::found`).

### The order of the lists (8.4)

The trade pane (`0x430850`, called by `0x432480` for a new exchange and
`0x434370` for an incoming one) walks the four lists of `0x5bcd40` one after
the other and adds a row for each item. It sorts nothing and leaves nothing
out, so the lists' own order is what shows, and what a player has not seen
shows too.

* **Planets** (`0x5b9630`) come from the giver's list (empire slot 181,
  `0x6763b0`, then `0x6b5080` for the empire, its sectors and their systems):
  each system in the order the empire came to have it, each planet in the
  order the system got it. The save keeps this order; the port has it in
  `Empire::holdings` and, for systems lost and won back, `Empire::systems`
  (`GameState::planet_order`). Planets gained in one turn join in map order,
  which is the port's own choice ("The order (7.4)" in
  [`economy-turn.md`](economy-turn.md)).
* **Technologies** (`0x5b9cb0`) come from `0x55bfe0`, which walks the map of
  technologies (`+0x3fc`) from its first key to its last (`0x415910`) and
  puts each at the end of its list (`0x5632c0`). The keys compare from the
  id's last letter back (`research::map_order`): `Beam_10`, `AFBeam10`,
  `APBeam10`, `CnBeam10`, `AFMass10` come before `Beam10M1`, a
  miniaturization. Miniaturizations are not left out, only later. `0x55bfe0`
  also passes over a known technology still funded at level 2 or more; none
  is, for a project's funding is set to 0 when it completes.

Checked on the original's turn 200 save: both sides begin as its screen does.

A computer empire draws its items by weight from these same lists
(`0x6207e0`, `0x6209b0`), so their order also decides which item a die lands
on, and the port's draws go by it too.

### Promises as items (pass 184)

An empire can promise a pronouncement: one to the empire it deals with
(`0x5babd0`), or one about a third empire (`0x5bb350`). The worth below is
to the giver, then to the taker. "Product" is gross product, and places are
the last power snapshot's, 1 the strongest.

**Between the two**, each from the relation in `TradePronounce` `CRmin`
(`+0xa50` on; `CRmax` is never read):

| Promise | When | Worth |
|---|---|---|
| `End Embargo` (11) | the taker has an embargo in force | the taker's product / 100; the giver's / 100 |
| `Ease Embargo` (12) | the same | the same / 200 |
| `End Sanctions` (13) | the taker has sanctions in force, and no embargo | the same / 300 |
| `Pay Tribute` (15) | neutral, and the giver placed more than (empires + 2) / 3 (2 to 10) below the taker | 18 and 12 times (taxes x a roll of 2 to 6 / 200) |
| `End Their Tribute` (4) | the taker pays the giver tribute | 30 for each tribute; 15 x relation |

The first three look for the taker's embargo or sanctions (`0x5b2f20` and
`0x5b2fb0` match the pronouncement's sender), but the giver is the one that
pronounces the end (original-bugs.md, 63).

**About a third empire** that both are in contact with (`0x5bde20`). The
relations of giver and third, taker and third, and giver and taker must be
within `Trade3rdPartyPronounce` (`+0x930`, `0x20` a row, from kind 6):

| Promise | Also | Worth |
|---|---|---|
| Sanctions (6), raise to an embargo (7), embargo (8) | neither has a treaty with it; the giver has no embargo on it, and sanctions only for 7 | 10 for each embargo and 5 for each sanctions on the taker + its product / 150, / 80, / 50; that same share x (places the third is above the taker + 1) / 10 |
| End embargo (11), ease it (12), end sanctions (13) | the taker has a treaty with it, the giver is not at war with it and has the embargo or sanctions | its product / 85, / 100, / 150; its product x 3.5%, 3%, 2% |
| Declare war (14) | the giver is not at war with it, the taker has no treaty with it, neither is in enforced peace | the relation of the two; the giver's wars x (its product / 100 / half its place, rounded up) |
| End trade agreements (9) | the taker has no treaty with it, the giver trades with it | (empires + 1 - its place) x (turn + 150); its product / 100 x (places it is above the giver + 1) / 10 |

`End All Treaties` (10) has a row and is never offered.

**Keeping one** (slot 10). Between the two (`0x5baae0`): the pronouncement
is made, its slots 1 and 2 run at once, and it is kept unless it lapses.
About a third (`0x5bb1d0`): it goes in that empire's list, without cause,
to be read in its turn; then `ModsCiv1Civ2` apply to the giver and the
taker, and `ModsCiv3Civ1` to the third empire and the *taker* (the sheet's
heading reads as if it meant the giver). Slots 7 and 8 do nothing, so a
promise's worth never changes.

**In the port**: `Goods::Promise`, `exchange::promises` and
`diplomacy::keep_promise`. The tribute roll comes from a stream of the turn
and the two empires, so the list is the same each time it is asked for. A
kept tribute carries its amount (`promised_tribute`, 9.5).

### Counter-offers (pass 185)

**Made** (order 89, `0x5be560`). When the reply roll of `0x620a70` says
counter (the ten points between `MaxStall` and `MaxCounter`), the empire
wants one thing besides from the empire that made the proposal. The list is
`0x5bcd40` for what that empire could offer, so every worth and weight is
that of its own offers. With `x` = its gross product x two rolls of 1 to 4 /
1000, the thing must be worth to it more than 9 `x` (rounded down) and less
than 11 `x` (rounded up), which is about 2% to 8% of the product. One is
drawn by weight (`0x6209b0`). When none fits, nothing is sent at all.

The weights, for a planet as in pass 183, for a technology 5 for each the
empire knows, and for a promise (`wars`, `punished`: how many empires are at
war with one, or have sanctions or an embargo on it; "ahead" is at least 1):

| Promise | Weight |
|---|---|
| End embargo, ease it, end sanctions, between the two | 5, 12, 20 x places the giver is below the taker x punished (taker) |
| Pay tribute | (places below the taker + 1 - the bound)² |
| End their tribute | √(relation - `CRmin`) + 3 x the taker's place |
| Sanctions, raise to an embargo, embargo on a third empire | 5 - relation with it / 5, / 7, / 10 |
| End embargo, ease it, end sanctions on a third | 2, 3, 5 x places the giver is below it x punished (third) |
| Declare war | wars - relation with it / 10; when the taker is at war with it, wars x -relation / 10 |
| End trade agreements | 7 - relation with it / 10 |

**Attached**: the proposal's status becomes 3, with the answer's emphasis,
and slot 8 sets `+0x48`. It goes back to its sender like an answer.

**Answered** by the sender, with order 88. The New Orions send no answer. A
computer empire asks slot 7: `0x5b74d0`, for everything but an exchange,
gives 0, which refuses. For an exchange (`0x5bd5c0`) it accepts when a roll
of 1 to 100 plus the message's value is above `MaxCounter`, or when what it
wanted to give and what is wanted besides come to no more than
(`MinTradeAmt` + 10) percent of what it gets. What is wanted besides counts
by its worth to the *other* empire (item slot 6; original-bugs.md, 64), but
a planet by its worth to its owner, as slot 8 has just valued it again. With
a counter-offer the value of a gift, a demand or an exchange uses the
sender's view (`0x5bccc0`).

**Settled** (`0x5b5000`). The sender's own proposal with a counter-offer,
and still status 3, counts as not answered and is dropped. Accepted, slot 4
applies the `AcceptMods` and hands over the wanted things, and the goods of
an exchange or a demand; then, accepted or refused, it goes to the other
empire, which keeps it if it stands at accepted when its own turn to settle
comes. A computer empire meanwhile answers it once more, as if it were new,
and can so refuse what was paid for, accept what was refused, or ask for
something else (original-bugs.md, 65).

**The rest of `0x620a70`**, ported with it: a treaty or trade agreement (21
to 30) of the kind the empire itself last sent is accepted, with emphasis 2.
A refusal of an empire placed more than 2 below becomes acceptance (emphasis
2) when a roll of 1 to 5000 is under (places - 2) x turn, and an acceptance
of one placed above becomes refusal (emphasis 4) when it is under places x
turn.

**In the port**: `Command::CounterMessage` (code 75), `Message::counter`,
`exchange::{counter, takes_counter}` and `ai::answer_messages`. A person
sees a proposal that came back with a counter-offer in the in-box and
accepts or refuses it there; one it has answered is not shown again. Since
pass 186 a person can make one there too. In
three games of 150 turns between computer empires 28 rolls said counter and
none found anything at that price: technologies cost too little next to
gross product.

### In a game of version 1.3 (protocol 159)

`GameState::weighs_trades` switches the above off or puts it right where the original's own code shows what was
meant: bugs 57, 58, 60 to 62, 64, 65 and the unread tables of the tone. A first offer of an exchange is also
weighed, which the original never does ([plan](../plans/fair-trades-1.3.md), with what is the original's and what is
ours). A demand's value to who answers is its base less its size (slot 5, `0x5bd090`), as the original means it
to be; a loss of relation counts a third while the relation is above 0 (`0x5b1fa0`).

### Not ported yet

Tribute's amount; the Senate's contact; the local player's notices; the
empires' war counters.

## Pass 69: the AI's messages (`0x6210b0`)

A computer empire's foreign office, in its senate step (`0x620620`),
asks `0x6210b0` about every empire it is in contact with, lowest id
first. That function first answers the messages it read (`0x620a70`,
above), then, unless the empire is the New Orions, picks at most one
message to send. The kind it returns drives the senate proposals
(`senate.md`).

### Two counters

* `+0xc` to `+0x12` (side): at the start of each side's turn
  (`0x5b3a20`) the four go up by one, and the one for the group of the
  kind at `+0x64` goes back to 0 (peace offers 16 to 20, treaties 21 to
  24, trade agreements 25 to 30, exchanges 31 to 33).
* `+0x64` (side): the kind of message the empire last sent the other.
  The relation's slot 1 (`tCivRelationship_v1`, receiving an order 90)
  puts the message in the receiver's list and the kind on the sender's
  side. Step 4 of every turn sets it back to -1 (`0x5bebf0`, `0x5b1be0`,
  `0x5b4b06`; none of 82 values in the original's saves of turns 30 to 60
  lasted a turn). **Gap:** the port never clears it, so the group's counter
  stays at 0 until the empire sends another kind.

### The builder (`0x5b6070`, AI flag set)

It reads the *other* empire's view of this one (`0x5b3700(other,
self)`) for its gates, and gives up at once when that view has given
up on diplomacy (`+0x20`). Five lists:

1. **Pronouncements**, in order: `Attaboy` (contact, this turn's
   relation change at least 1, no war), `Warning` (contact, the casus
   belli fell a `CasusBelli` band this turn, no war), `Threat`,
   `Impose Sanctions` (no sanctions or embargo held yet), `Increase
   Sanctions to Embargo` (sanctions held, no embargo), `Declare Embargo`
   (no embargo), the first three needing contact and, unless the senate
   settles it, a stance of neutral or war; `End Sanctions`, `Ease
   Embargo`, `End Embargo` (each with the matching flags, contact, and a
   stance of neutral or war), `End Tribute` (flag
   4), `End Their Tribute` (flag 8), `End All Trade Agreements` (any
   held), `End All Treaties` (one in force) and `Declare War` (the
   other's view has flag `0x400`, or the stance is treaty or neutral).
   The three sanctions and the two endings pass with no further check
   when this empire has a senate seat and the senate punishes the other
   with sanctions (`Impose Sanctions`), an embargo (the next two) or
   isolation (the endings). Otherwise each asks `0x5b7850`: the
   relation within the kind's `CRMinAsk` to `CRMaxAsk`, this empire's
   casus belli within `CBMinAsk` to `CBMaxAsk`, and the other has not
   given up. `Ease Embargo` uses `Increase Sanctions to Embargo`'s
   bounds. The ends of trade and treaties are also barred by flags
   `0x8000` and `0x4000`, which nothing sets.
2. **Peace offers** 16 to 20, at war only, when list 1 is empty and the
   other's peace counter is above 2.
3. **Treaties** (when lists 1 and 2 are empty, and two dice of ten fall
   below the other's treaty counter): `Non-Aggression Pact` (contact
   level 1, no war, no treaty), `Def Alliance` (after a pact), `Full
   Alliance` (after a pact or a defensive alliance), and `Fulfill
   Alliance Obligation` for each ally at war with this one's enemies.
   None when this empire is at war (empire slot 309, `+0x5c8`) with an
   empire that holds a treaty with the other (`0x5bde20` lists the
   empires in contact with both); that also counts as a find.
4. **Trade agreements** (nothing found so far, no embargo from either
   empire in force, `0x5b2f20`, and the other's trade counter above two
   dice of ten): economic, intelligence (a treaty in force), research,
   open border (an economic agreement held). Economic and research need
   contact level 1 and no war; when one is held, the offer is to improve
   it, built only when its size is more than `ImprovementReq` times the
   held size.
5. **Gifts, demands and exchanges** (the exchange counter): see "Gifts,
   demands and exchanges of technologies (pass 182)".

Each kind that passes is built and asked for its interest (message slot
6, through `0x5b5ff0`); one of 1 or more goes in the list at that
weight. A declaration of war's cause (`+0x4c`) is the other's flag
`0x400`; the ends of trade and treaties have none.

### Interest (message slot 6)

* `Attaboy` (`0x5c8310`): a roll of 1 to 100 at most the relation's
  change this turn (doubled with this side's flag `0x100`, at least 1)
  gives its `LottryWt`; -1 for a senate member when the other is
  isolated.
* `Warning` (`0x5c8420`): the same with the fall in this side's casus
  belli (doubled with `0x200`). `Threat` (`0x5c8520`) with the fall in
  the relation (`0x400`).
* `Declare War` (`0x5c8f50`): its `LottryWt` when this empire holds
  sanctions on the other. Otherwise checks against `DeclareWarChecks`
  with a roll of 1 to 100 plus (relation + casus belli) / 4 plus
  `BaseCore` up to 60 plus the governments' view: `Fair Reaction`
  (casus belli below its `CBMax`, roll below 50) after losing this turn
  more than 10 population or any planet value without a treaty, more
  than 12 or a planet value above 150 with one; `NoWarHateGuts` (no
  roll) or `TreatiedHate` (roll below 40) when no war is under way and
  the casus belli is below their `CBMax`; and, when none passed,
  `MeansWarCount` (roll below 30) once the "this means war" count
  reaches its limit. Each failed roll applies the row's `FailMods`
  (`DiploPts`) to the relation.
* The rest (`0x5b74e0`): a roll of 1 to 100, plus the empire's own
  modifiers with the kind's tag (`OffPeace` for peace, `TretyAsk` for
  treaties, `EconomTA` and `ResrchTA` for those agreements), plus
  message slot 5, how warmly the other would take it, read from the
  other's view: its attitude for pronouncements (`0x5c7d70`), (casus
  belli + 1) / 2 + `BaseCore` up to 60 + governments + `CRPeaceT` for
  peace (`0x5c9420`), its attitude + `CRTreaty` for treaties
  (`0x5c98a0`), (relation + 1) / 2 + `BaseCore` up to 60 + governments +
  `CRTradeM` for trade (`0x5c9d30`). Offers (treaties, trade, peace,
  `End Tribute`) need at least their `AskingCheck`; pronouncements at
  most. Peace offers add 0, 0, 5, 10, 20 or 40 by the number of wars
  (slot 309, at most 5) and must also pass a roll of 1 to 8 at most 3,
  2, 1, 4 and 2 for kinds 16 to 20. A senate member gives -1 to
  treaties, trade and attaboys while the other is isolated, and to
  ending sanctions, embargoes and tribute while it is punished at all;
  its sanctions, embargoes and endings use `SenateSanctions` (`Voting`,
  `Lottery`) instead when the senate punishes the other with the
  matching punishment.

### The pick (`0x6210b0`)

With its own flag `0x400` (an answer with emphasis 6, a demand), a roll
of 1 to 100, plus 100 when its place in the power ranking (`0x6ba1b0`)
is more than twice as high as the other's, below 25 adds a justified
declaration of war at weight 50 to list 1; 100 or more builds an
gift instead (pass 182). Then the first list that is not empty is
drawn from (`0x620ff0`: a plain weighted list, mode 0, no thresholds).
A `Threat` with an item to back it becomes that item's message
(`0x5c7e10`). A declaration of war on the New Orions is dropped unless
empire slot 329 (`0x67d480`) allows it: one of the empire's own research
fields must be past level 24 (plan 9.45). So is a message of the kind sent last
(`+0x64`). Otherwise the emphasis is `rng(0, 4) + rng(0, 4)` and order
90 sends it.

### What the port does

`foreign_ai::choose`, run by the AI's `foreign_office` step before its senate
play, sends lists 1 to 4 with `SendMessage` and gifts and list 5 with
`SendOffer` (pass 182), and calls on allies with `CallAlly` (pass 188).
Left out: the `FailMods` of a failed war check (applying them would change the relation from inside
the orders). The number of wars is slot 309's counter
(`Diplomacy::wars`, plan 9.9), place as the last power snapshot's, and
slot 329 as the original's (plan 9.45; before, never). Each side keeps the
four counters and the last kind (`Side::proposal_turns`,
`Side::last_sent`).

## Threats and calls on allies (pass 188)

**`Threat`** (3).

* When (`0x5c84c0`): in contact, not at war, the relation fell a
  `RelationBar` band this turn (`0x5b29d0`), and the kind's ask bounds.
* Interest (`0x5c8520`): a roll of 1 to 100 at most this turn's fall in the
  relation (doubled with this side's flag `0x400`, at least 1) gives its
  `LottryWt`.
* Slot 2 (`0x5c8590`) sets flag `0x400` on the receiver's side, the flag a
  demanding answer leaves. From then on the empire that threatened can
  declare war on the other with cause, and the one threatened may answer
  with a war of its own or a gift (`0x6210b0`, above).
* A threat can name what it threatens (`+0x50`, a kind of message, -1 for
  none), which slot 1 (`0x5c85c0`) notes on the sender's side at `+0x24`,
  and a threat of war sets flag `0x1000` too. The constructor, the builder
  and the message factory all put -1 there, so the step that would carry a
  threat out never runs. Not ported.

**`Fullfill Full Obligation`** (24) asks an ally to fight one enemy, whose
slot is at `+0x4c`.

* When (`0x5c9a40`): the two have a defensive or full alliance and the
  sender is at war with an empire both are in contact with (`0x5bde20`) and
  the ally is not at war with. Under a defensive alliance it must be that
  enemy who declared the war (`0x5b3580`). There is one message for each
  such enemy; the ask bounds are not read.
* Interest (`0x5c9bb0`): its `LottryWt` in a full alliance, half of it in a
  defensive one.
* The answer is rolled as a treaty's is (slots 5 and 11).
* Accepted (`0x5c9c30`, slot 4): unless the ally is at war with the enemy
  by then, or has no record with it, it declares war on it with cause.
  Slots 1 and 2 of the declaration run at once, then it goes in the enemy's
  list of messages to read (`+0x5c`), marked done.

Ported as `Threat` through `SendMessage`, and the `CallAlly` order with
`foreign_ai::obligations` (whom an ally can be called against) and
`diplomacy::join_wars`, run right after the answers are settled. A person
finds both in the list of messages to send. In four games of 200 turns with
eight computer empires, 15 to 26 threats were sent, and 8 to 15 calls were
accepted.

**On loading** (`0x5b54e0`), each side keeps only the low four flags (the
sanctions, the embargo and tribute). Who declared war and which answers and
threats it heard are forgotten; the import does the same.

## The ambassador's words (8.4, 9.58)

View Incoming Messages shows a speech in `MsgTranR`. Everything here is
traced unless it says otherwise.

**When.** `0x43bf00` puts every message in every read list into words, empire
by empire in id order, when the main screen is built (`0x450220`, each turn
and each load), and keeps them; `0x42f760` shows them. The dice are C
`rand()` (`0x7bc1f0`), not the game's stream. When the other empire's
ambassador, the player's ambassador to it or the player's ruler is missing,
the words are the message's name.

**The generator** is `tDiploMatic` (`0x5cb5e0`), over the tables of nine
files (`Diplo`, `DiploFormatLists`, `DiploPEmphasisLists`,
`DiploREmphasisLists`, `DiploLeadIns`, `DiploOffers`, `DiploTables`,
`DiploExcuses`, `DiploSpeeches`), found by table name in any file.

1. **What sort of message.** From the other empire and with no
   counter-offer, it is new: kinds 0 and 16 to 30 are a `Proposal`, 1 to 15
   a `Declaration`, 31 to 33 an `Exchange` (`0x5cbcb0`), put with the
   message's emphasis (`Beg` to `Demand`). Any other is a `Reply`, put with
   the reply's emphasis (`Humble` to `Insulting`), its table named by the
   status (`Refusal`, `Noanswer`, `Stall`, `Counter`, `Accept`).
2. **The format** (`0x5cd100`): `Proposal Formats` (exchanges too),
   `Declaration Formats` or `Reply Formats`. From row `rand() % rows` down,
   and round, the first whose cell in the *player's ruler's* species column
   is blank or 1. A species with no column gets no words; no playable one
   is without.
3. **Each word of it** (`0x5ccda0`). One without `%` is a string's id, or
   stands for itself. One with `%` is looked up in `Definitions`, by itself
   and then with its number as `X` (`%offer1` as `%offerX`), for a table and
   a type:

   | Type | What it gives |
   |---|---|
   | 0 | the ambassador (`AMBSADRU` first, `AMBSADRL` later on), the ruler's name, the player's empire |
   | 1 | table `Proposal` or `Reply` + name + emphasis; from a rolled row on, the first whose `Speaking`, `Target`, `Leader` and `Religion` are all 0 |
   | 2 | the row whose `Tag` is the kind's (`0x91a064`), column `Choice1`, or the next row down that has one; an exchange rolls among rows 16 to 30 (given) or 32 to 46 |
   | 3 | the row named by the sort of message, column `Format` |
   | 7 | an excuse: the ambassador's nature picks a row of weights, a roll the kind of excuse, and another roll the row |

   `%REP`, which has no definition, is the reply's own table. What a table
   gives is a string's id or a format of its own.
4. **In a string**, `%race%`, `%name%`, `%ldr%` and `%mode%` are put in
   (`0x5cb450`). Any other `%word%` goes to `0x5cd230`: `%value2%` is the text at
   `+0x10` of what the generator is given, anything else, `%value%` too, the text
   at `+0xc`. The game's one such record (`0x957f84`, the part given at `+0x10c`)
   starts as zeros and nothing writes either field: `0x43bf00` sets the names, the
   kind and the emphasis only. No text is an empty one (`0x6e7000`), so the word is
   dropped. The kinds that ask for one are an armistice (17), a Peace Accord (18)
   and a conditional surrender (19): "on these terms: %value%" ends in nothing
   (traced 2026-12-29).
5. **Joining.** Nothing is trimmed, added or tidied on the way to the screen
   (traced 2026-12-25; not seen on the original's screen). The strings' loader
   (`0x6e7ea0`) ends a key at the first space or tab and keeps every character
   after it to the line's end, so `SPACE` is a space and `OPQUOT` is `. "`.
   The lookup (`0x6e8490`) copies the string; `0x5ccda0` adds a format's plain
   words, and `0x5cc940` what a table gives, with nothing in between
   (`0x6ea220`, `0x6ea430`); `0x43bf00` keeps the result and `0x42f760` gives
   it to the text box.

   The stray marks are therefore in the sheets. Rows 1 to 8 of the 80
   `Proposal Formats` put `WE1` (`. We `) after `OPQUOT` or after a lead-in,
   which ends in a stop of its own, and rows 5 to 8 put `SPACE` before
   `OPQUOT`:

   | Rows | What meets | Reads |
   |---|---|---|
   | 1, 2 | a lead-in, `WE1` | `... galactic leadership. . We want to ...` |
   | 3, 4 | `OPQUOT WE1` | `ponders calmly. ". We want to ...` |
   | 5, 6 | `SPACE OPQUOT`; a lead-in, `WE1` | `ponders . "... leadership. . We want to ...` |
   | 7, 8 | `SPACE OPQUOT WE1` | `ponders . ". We want to ...` |

   Each row is as likely as another for a playable species, so one proposal,
   gift or exchange in ten reads so. `Declaration Formats` and `Reply Formats`
   use neither piece.

An ambassador's nature is always 0, `Garden Variety`: ambassadors are plain
leaders (`tLeaderFB`), and that slot of theirs returns 0 (`0x68f590`). The
relation plays no part. The faults are bugs 115 to 117.

**In the port**: `moo3_data::rules::diplo_words` reads the sheets,
`ambassador.rs` in the client makes the words. The dice are the same C
`rand()`, but seeded from the message (turn, place in the list, empires, kind,
emphasis, status), so it reads the same however often it is opened and the
game's random stream and state hash are untouched. The same message can
therefore read differently in the two games; both are from the same tables.
The row a kind without a `Tag` repeats (bug 115) is found by going through
the turn's messages in the original's order, from row 0 each turn; in the
original it also lasts from turn to turn, which the port does not follow.
Without sheets, or without words, the message's name shows.

**In a game of 1.3** (row 10.19, [plan](../plans/ambassadors-speak-1.3.md))
`ambassador_v13.rs` makes them instead, from the same sheets and dice, with our
own lines (`ambassador_words.txt`) where the sheets have none or a wrong one.
What the sheets' codes stand for, and how sure that is:

| Code | Meaning | How sure |
|---|---|---|
| `Speaking`, `Target` | the species, by table `Species Values` | certain |
| `Leader` 1 to 6 | the ruler's row of `PersPriority`: Diverse, Homogenist, Diplomatic, Terraforming, Economist, Expansionist | read off what the lines say, not traced |
| `Leader` 11, 13, 14 | not known; those rows stay unused | |
| `Religion` 1 | a religion, which no empire has; unused | certain |
| rows of `Excuse selection` | the ruler's `PersNature` | the names match, but for `Pacifistic` |
| `%loaded:N%` | an index into words that do not fit the sentence; those lines are replaced | read off the sheets |

## A gift received (8.4)

Read in the program; nobody has seen the original show one.

* **Its words** are an exchange's. `0x5cbcb0` calls kinds 31 to 33 `Exchange`;
  `%ITM` (type 3, `0x5cd5b0`) takes the row of `OfferItems` so named, whose
  `proq` is a string's id. The rows `Offer` and `Demand` there are for sorts of
  message the function never sets (bug 177).
* **It lists answers.** The flag that hides them (`+0x44`) is 0 for a status of
  2, 3 or 8 (`0x43bf00`, jump table `0x8f7194`; read at `0x43451c`). A new
  message has 8 (`0x5b5920`). Slot 2 of a pronouncement makes it 6 (`0x5c7df0`);
  a gift's (`0x5bce20`) calls `0x5b7ae0` instead and leaves it at 8.
* **It is given whatever the answer** (bug 178). `0x5b5000` calls slot 4 with
  every answer, and a gift's (`0x5bcff0`) hands its items over without looking
  at the status. A demand's and an exchange's end in `0x5b5fb0`, which applies
  the `AcceptMods` (slot 3) and hands over a counter-offer's items (`0x5bc8a0`);
  a gift's does not, so its `AcceptMods` in `ForeignRelations` are never used.
* **Read again**, by the giver with the answer or by the taker after a Stall,
  slot 2 works out its warmth again. The worth is nothing once the taker has the
  thing, the product it is divided by is always the taker's (`+9`), and the
  `CRLarges` added, and charged twice, is the reader's.
* The giver hears that the offer was declined, countered or accepted. A computer
  refuses a counter-offer to its gift (slot 7, `0x5b74d0`).

In the port: `diplomacy::can_counter`, `read_messages`, `settle_replies`; until
protocol 39 a gift was only read (`PastRules::gifts_take_no_answer`).

**In a game of 1.3** (protocol 172, [plan](../plans/ambassadors-speak-1.3.md), "The gift rule")
a gift is handed over once and only when it is accepted, with what a
counter-offer to it asks for (`DiplomacyRules::gifts_need_a_yes`,
`exchange::still_given`); it warms once; and a computer accepts every gift.
Its `AcceptMods` stay unused there too.

## A trade offer from an empire at war (8.4)

QA saw one in the original: an "Improve TA: Economic" from an empire at war
with the player. Traced from sending to showing:

* **Sending** (`0x5b6070`): economic (`0x5ca2f0`), open border (`0x5ca9e0`)
  and research (`0x5ca7d0`) agreements need the stance below 3 (war) and
  contact 1, new or improved; intelligence (`0x5ca6a0`) needs a treaty in
  force. None is offered at war. `foreign_ai::trade` has the same checks.
* **Reading** (`0x5b3a20`): the stance is not looked at. Starting a war
  drops the agreements held, not the messages on their way.
* **Showing** (`0x43bf00`, `0x4355a0`): the stance is not looked at either.

So an offer sent in peace is read and shown beside the war declared the same
turn, which fits what QA saw. That it happened so in QA's game is inferred,
not proven. In the 102 original saves looked through, none of the 138 unread
trade offers is between empires at war. The port does the same
(`a_trade_offer_is_still_read_when_war_comes_with_it`), so no rule changed
here. What did change is what reading a proposal does; see "Where a proposal
goes".

## The talking ambassadors (9.19)

The exchange panel always has the ambassador's still (`pic_dip_<race>00`, set at
`0x432da7`). With GAME OPTIONS' diplomacy animations on (`0x97a062`), viewing an
incoming message plays clips over it, with voices (`0x42f760`, called by
`0x434370`, which shows a message).

**Which clips** (`0x42f520`). They are drawn for every message as the main screen is
built, right after the message's words, with C `rand()`:

* The race (`0x42f170`, 0 to 16) picks a clip name (table `0x8f5438`, `POL Human %c
  %02d`) and a voice name (`0x8f547c`, `Po%cHum%02d`). Several races share a voice:
  Eoladi and Imsaeis `Eth`; Grendarl, Raas and Sakkra `Sau`; Klackon and Tachidi
  `Ins`; Nommo and Trilarian `Ith`.
* The letter is the mood, from the message's emphasis (slot `0x34`): `C` for Beg and
  Plead, `N` for Reason and State, `A` for Argue, Declare and Demand.
* A number from 1 to 6 is rolled until three different ones have a clip. A number
  already taken is rolled again for free; after 100 other tries it stops with what
  it has (the Antarans have one clip a mood).
* Each clip brings the voice of its own number, whether there is such a file or not.

**How they play.** `tBinkMultiMovieDisplay` (`0x465e00`) plays each clip once, one
after another, and its last picture stays. `tMultiSoundFilePlayer` (`0x72aa20`)
plays the voices one after another at their own pace; a voice that has begun is not
stopped when the panel goes.

**The port.** `clips.rs` draws and plays them, and `Mixer::talk` says the voices. The
dice are seeded from the message, like those of its words, so a message always
draws the same clips and the game's random stream is not touched. The clip goes
inside the still's white frame (402 x 301, the clip 400 x 299). Until the first
picture is ready the still shows, where the original is black for a moment.
