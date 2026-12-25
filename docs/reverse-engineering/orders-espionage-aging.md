# Orders, espionage and "aging the galaxy"

Third reverse-engineering pass on the GOG v1.25 `moo3.exe` (Ghidra 12.2,
2026-12-10). It follows `turn-and-multiplayer.md`. The notes are in our own
words, and no decompiled code is kept in the repo. Addresses are virtual
addresses.

## TL;DR

* **Orders are persistent objects.** A player order is a `tAICommand*`
  event. It carries the target object's 32-bit ID, an optional second
  object ID, a flag byte, a **command type (0-103)** and 0-5 64-bit
  arguments (or a data buffer). When it runs, it attaches itself to the
  target object, so standing orders such as build queues are literally lists
  of command objects. Two commands with the same type, target and key
  arguments count as the same order (most likely the newer one replaces
  the older).
* **Object IDs are packed handles**: owner empire, object kind and index in
  32 bits. Every order refers to game objects only through these IDs, which
  is what makes orders serialisable and identical on every PC.
* **Step 6 of the turn is espionage, not AI.** The five passes over all
  empires drive the intelligence office's spy agents through five ordered
  phases. Detection is a d100 roll against a sum of modifiers.
* **"Aging the galaxy" order** is mapped down to the per-empire calls:
  random events, the empire update and treasury, galaxy-wide passes,
  diplomacy upkeep, contact history, eliminations. The formulas inside are
  the next pass.
* **The command-buffer key is weak.** Each 8-byte key is drawn from the C
  library `rand()` (a 32-bit LCG), and each nibble comes from only four
  values. That makes 2^16 possible keys, and they are predictable from the
  seed. It discouraged casual peeking and nothing more.

## Orders (`tAICommand` family)

### Layout

| Field | Size | Meaning |
|---|---|---|
| event header | 8 + 1 + 2n | Tag (`AICMD  0`..`AICMD  5`, `AICMD  B`), recipients (see `turn-and-multiplayer.md`). |
| target | u32 | Object ID the order applies to. |
| second object | u32 | Optional (0 = none), e.g. a destination. |
| flag | u8 | 0 = normal, 1 = alternate execution path (see below). |
| command type | u32 | 0..103. |
| args | 0-5 × i64 | `AICMD  0`..`AICMD  5`. |
| buffer | 3 × i64 + u32 length + bytes | `AICMD  B` (`tAICommandWithBuffer`) for variable-size orders. |

All fields are big-endian on the wire, like every other event.

### Command type table

`0x61d270` fills a 104-entry static table (`0x9c5300`, 24 bytes per entry).
Per type it stores:

* `+4`: how many arguments make two orders "the same order" (0 to 3), used
  when a person's order is kept (below): a new one replaces the kept one
  for the same thing.
* `+5`: for how many turns a person's order of the type is kept: 0 (not
  kept), 10, 12 (types 6 and 61) or 20 (types 18 and 92).

**Kept orders.** When a person's order (`+0x10` is 0) of a kept type is
carried out (`0x61ce10`), the empire's AI makes a record of it, with a
weight of twice the ruler's ability and 5, that loses 2 each turn. Its
ministers read these records and move away from the person's choice only a
little (`10 - weight`) while one lasts. Readers found: the viceroy's tax
rate (type 4, [`government-unrest-research.md`](government-unrest-research.md)),
its spending split (type 6, [`planet-governor.md`](planet-governor.md),
"Requests"), the research sliders (types 57 and 58) and the finance
adviser (types 59 and 60). The last two change nothing for a person: after
turn 1 neither minister sends sliders of its own for one. Type 60 has no row
of its own in the table, so it is never kept.

In a save the records of an empire are its AI's (`moo3_data::gam::players::Trade`,
used as saved): the arguments (type 4: the rate; type 6: the category, the share
and the category's fixed cost in thousandths), the type, a byte that is 1 for an
order carried out, the target, `+0x10`, the weight, what it loses a turn, a minus
sign (45) and the turns left. The target is an id (`0x68fea0`): owner in bits 26
to 31, kind in 23 to 25 (6 is a planet), orbit in 12 to 15, star in 0 to 7.

### Order of execution

Orders wait in one list kept sorted by `0x61ca30`: by type, and types
`0x2a` to `0x50` by their second argument too. An order equal to
one already there goes in front of the equal one the binary search lands
on. Before the turn `0x4a6480` sorts every player's orders into one list
the same way.

The port does not follow this. It carries out each empire's orders in the
order they were given, empire by empire. A person's screens show what each
order does as it is given, and orders on a build queue name places in it,
so another order could end in a different queue from the one shown. The
difference can only show when orders of two empires, or two orders of
one, touch the same thing in the same turn.

### Who issues which types

`tools/re/cmdsites.py` finds every place a command object is built and
records its type. 70 of the 104 types have at least one creation site:

| Types | Issued from | Likely area |
|---|---|---|
| 1, 7-12, 22, 59-60, 76, 95 | `tEmpire` methods | Empire-wide settings (taxes, budget sliders, policies). |
| 36, 72, 74 | `tPlanet` methods | Per-planet orders. |
| 46, 47, 49 | `tSector` methods | Sector orders. |
| 65, 75 | `tSystemImp` methods | Star-system orders. |
| 29 | `tIntelligenceOffices` | Spy assignments. |
| 21 | `tAICommerce` | Trade, issued by the AI. |
| 40 | Senate bill screen (`FO_SenateBill`) | Orion Senate vote. |
| 57, 58 | Screen with `skool*` controls | Leader or "school" related (unconfirmed). |
| 98 | System view (`SUNCOL*` star colours) | System-level order from the map. |
| 101 | Planet development screen (`DEA*`, food production) | Planetary development (DEA) settings. |
| 103 | `tRecDEA` | Recreation DEA. |
| 100 | (any) | Gives the empire back to the person when auto-run ends: the player's type becomes 2 as the turn's orders are carried out (`0x61cda0`, given by `0x4d0440`). |

The AI's ministries (`tAICommerce`, the intelligence office...) build the
same command objects as the UI, which confirms that **AI and human orders
share one path**. The full name list is left for later, because most types
are only reached through `tEmpire` virtual methods called from UI and AI
code.

### Execution

When orders are applied (turn step 5) each command:

1. looks up its target through the object-ID resolver (`0x68fea0`);
2. registers itself with that object (`tPlanet`, `tSector` and
   `tPoliticalUnit` keep a list of pending commands; the remove method takes
   them off again);
3. calls the target's handler. With flag 1 it also logs a sitrep-style
   message built from the empire, the command type and its arguments.

## Object IDs

The resolver at `0x68fea0` decodes a 32-bit ID:

| Bits | Meaning |
|---|---|
| 31-26 | Owning empire (0-63; 32 slots used). |
| 25-23 | Object kind (0-6): empire-level singleton, leaders, fleets/task forces, ships, planet/system jobs, political units/sectors, star systems and their contents. |
| 22 | Sub-kind flag. |
| 21-0 | Kind-specific index (low byte is usually the slot, upper bits pick a sub-list). |

The resolver checks that the object it finds still has that exact ID and
returns nothing otherwise, so a stale order fails safely when its target is
gone. Copy this design: stable, generation-checked handles for every object
that orders can point at.

## Step 6: espionage in five phases

`tEmpire` owns a 400-byte intelligence office (`tIntelligenceOffices`, set up
in the empire constructor). Turn step 6 runs five of its methods, each over
**all empires before the next one starts**. Each pass works on the list of
spy agents, keyed on an agent's pending order (`+0x78`) and status (`+0x58`):

1. Agents whose order is "3": handled first (looks like recall or retire).
2. Agents whose order is "2": **detection / counter-intelligence**. The code
   adds up several modifier terms (agent and target skills, security level,
   a difficulty table chosen by mission type) and compares them with a
   **d100 roll** (integer random 1..100). On success the agent is caught or
   the mission fails, and a sitrep message is posted.
3. Agents with status 3: missions in progress resolve.
4. Agents whose order is "1": take up a new assignment (status becomes 2,
   with a sitrep).
5. Upkeep: every active agent is updated, and an agent whose remaining
   value (a counter on the agent, possibly cover or health) reaches zero is
   removed with a sitrep. Agents with a low value are flagged.

Because every empire finishes a phase before any starts the next, the result
does not depend on empire order. Our sim should keep this "phase across all
empires" structure for espionage, and probably for diplomacy and combat
scheduling too. The `Spy*` and `Intelligence*` spreadsheets hold the numbers;
which columns feed the detection sum is a job for the column-usage pass.

## Step 14: aging the galaxy (`0x4ac190`)

The order of calls, one level down:

1. Per-player reset (`0x4a38f0`).
2. **Per empire**: sector-level update (`tEmpire` slot 49, which delegates to
   the sector code).
3. **Random events** (`0x6baba0`): ongoing events tick down and expire. Then
   a number of new events is rolled from the number of empires. Each picks a
   random empire, then a row from the `RandomEvents` table by **weighted
   random choice**, and creates and applies it.
4. Event effects applied, a senate/political step (`0x5c1a00`), then a
   per-empire hook (slot 47).
5. **Per empire, main end-of-turn update** (slot 44, `0x6736f0`): turn
   counters; budget reset; leaders, fleets and ground forces updated;
   **production, growth and morale for the empire's planets**; recompute
   three empire totals kept in the empire object; a special check during
   the first 9 turns involving the home system's neighbours. Planet
   production and growth are most likely among the unnamed sub-calls here.
6. A pass over a galaxy-wide object list (`0x403a90`, method `0x100`).
7. **Per empire, treasury** (slot 77, `0x673a20`): income from all planets,
   minus upkeep, plus a named modifier, clamped to a minimum; then research
   and several sub-totals; then another sub-step on the empire's AI
   object.
8. Two more galaxy-wide passes (`0x403a10`, `0x403a50`) around
   `0x6b6260`. This step was first read as a statistics snapshot. It is
   not: `0x403a10` is every star's turn (each planet's specials, growth
   and ownership check, then the growth spill, then exploring), and
   `0x6b6260` is **migration** (see [`migration.md`](migration.md)).
9. **Diplomacy upkeep** (`0x5be770`): pending treaty messages delivered;
   every empire above an eighth of the galaxy's total in some measure gets a
   modifier tagged `OrbtLimt`, probably the Orion Senate's check on
   oversized empires.
10. **Contact history** (`0x6b9750`): for each pair of empires, the turn they
    first met, last met and last were at peace, plus averages used by the
    diplomacy AI.
11. Local player's per-turn report (slot 223).
12. **Eliminations**: each empire is checked and, when the check fails, the
    player is notified as eliminated. The exact condition is not decoded
    yet.
13. Snapshot of the turn for the autosave (`0x4ac000`), then reseed of the
    random table.

The next pass should name the planet-level calls inside step 5 (production,
growth, research), because they hold the economy formulas.

## Turn step 5 per empire (`tEmpire` slot 78)

Before aging, right after orders are applied, each empire:

* runs any queued per-fleet actions;
* pays its running costs in a fixed order: categories 8, 2, a carried-over
  amount, 7, 4, 5, 1, 9 are subtracted from the treasury;
* resets the per-turn spending counters;
* lets the AI ministries act if the empire is AI-controlled (the code
  dynamic-casts to `tAIEmpire`);
* updates the intelligence office and the empire's sitreps.

## Command buffer key (anti-peek)

`0x4a6190` builds the local player's `EPCMDBUF`: it serialises every pending
command, zlib-compresses them, then XORs them with the player's 8-byte key
made by `0x6fb860`. Each key byte is two nibbles, each picked by C `rand()`
mod 4 from {5, 6, 9, 10}. The key has 16 bits of entropy and comes from a
predictable 32-bit LCG, so any client could brute-force it at once. We
should use a hash-commit (send `SHA-256(orders || salt)`, then reveal) for
the same purpose.

## Open items

* Names for all 104 command types (needs the UI and AI call sites of the
  `tEmpire` order methods).
* Planet-level production, growth and research formulas (inside step 5 of
  aging).
* When AI empires generate their orders relative to the human players'
  submission.
* Combat rules (`tQuery_*`) and column usage of the spreadsheets: project
  plan items 2.8 and 2.9.
