# Verdicts for 146 functions nobody had read (plan row 9.94, read from the code)

The summary of row 9.94, with every gap ranked, is
[`unchecked-rule-functions.md`](unchecked-rule-functions.md). The plan for the row
([`../plans/unchecked-rule-functions.md`](../plans/unchecked-rule-functions.md)) lists functions
of the original `moo3.exe` that sit in rule classes and had no verdict. This part reads 146 of them: the 132 of the first cut and 14
more that were added while the work ran. Each was decompiled with Ghidra,
its callers were found (by direct reference and by the slot it holds in its
class's method table), and the port was read where the verdict needed it.
The port was compared at main `081bbffa` (2026-12-24). No game code was
changed and nothing was built or run.

The rows are in [`function-verdicts.tsv`](function-verdicts.tsv) with `9.94`
in the row column. Status lives in [`../project-plan.md`](../project-plan.md),
not here.

## Counts

| Verdict | Functions |
|---|---|
| Covered | 62 |
| N/A | 80 |
| Gap | 4 |
| Unsure | 0 |
| **All** | **146** |

By area:

| Area | Covered | N/A | Gap |
|---|---|---|---|
| Economy (planets, regions, systems) | 19 | 21 | 3 |
| Space combat | 22 | 17 | 0 |
| Galaxy (stars, systems, travel) | 4 | 11 | 0 |
| Diplomacy | 5 | 8 | 0 |
| Ships (orbitals, system ships) | 7 | 1 | 0 |
| Leaders | 2 | 5 | 0 |
| Events | 0 | 5 | 0 |
| Screens | 0 | 5 | 0 |
| Other (start-up tables, library code) | 0 | 4 | 0 |
| Orders | 3 | 0 | 0 |
| Victory | 0 | 2 | 0 |
| Ground combat | 0 | 0 | 1 |
| Research | 0 | 1 | 0 |

Why the 80 are N/A:

| Reason | Functions |
|---|---|
| Nothing in a shipped game reaches it (no caller, or a caller that never runs) | 20 |
| Destructor | 19 |
| Screen code or text | 18 |
| Reads or writes a save or network stream | 5 |
| Event effect no shipped table uses | 5 |
| Passes a call on, or keeps a figure the port works out when asked | 5 |
| Start-up table | 4 |
| Look-up with no rule | 3 |
| Library code | 1 |

## The four gaps

Ratings: 1 changes most turns, 2 common situations, 3 rare or only what a
screen shows, 4 unreachable in a shipped game.

### 1. Seats of government are destroyed when their region is lost (`0x6a2eb0`, rating 2)

**The original.** Planet slot 264 (`+0x420`) takes a region. For each of the
region's two general areas (region slot 33, `0x6bc980`) of type 5
(government), it asks every building whether it is a seat (building slot 4,
`0x664580`: 1 for `SystSeat`, 2 for `ImpeSeat`). For each seat it calls planet
slot 263 (`0x6a2740`, which clears the empire's note of the planet holding the
Imperial Seat, empire slot 15 `0x6761b0`), then marks the building destroyed
(building slot 6, `0x6645d0`). The area then removes its destroyed buildings
(area slot 23, `0x66b630`).

It is called from three places:

* `0x6a2c40`, a planet leaving its owner (conquered, broken away, given
  away): for every region whose owner is the planet's owner.
* `0x69c8b0`, the planets' ownership check: for every region of a planet
  that is lost because too few people are left.
* `0x6bca90`, the region's set-owner: when a region of the planet's owner is
  taken by another empire in a ground battle (the same step that makes it
  Subjugated).

So a system seat or the Imperial Seat never changes hands. It is also lost
when an invader takes its region and the defender later wins the region
back.

**The port.** Nothing removes them. `breakaway.rs` (a planet leaving its
owner) and the conquest in `ground.rs` leave `Region::area_buildings` as it
was, so whoever takes the planet has the seats, and a defender who wins a
region back still has them. What reads the seats sees them standing:
`governor.rs` (`has_system_seat`, so the new owner's governor does not build
one) and `gov_areas::holds_the_seat`.

### 2. Queued areas past the fourth item are un-queued each turn (`0x6aea70`, rating 2)

**The original.** Planet slot 228 (`+0x390`) is called once in every planet
AI run (`tAIPlanet` slot 18, `0x64f4a0`), after the scrapping of farms and
mines and before the improvement queue is checked (`0x64ba60`). The call has
no condition, so it runs for a person's planets too. For every zoning place
(colony `+0x74`, count at `+0x70`) in state 1 (queued) it looks at the first
four items of the improvement queue (colony `+0x5c`) for an area (item type
2) of the place's kind and region. If there is none it sends order 62,
action 1, kind 0 for the place (planet slot 214, `0x6adef0`). That order
(`0x6ae2a0`) empties the place and takes its area out of the queue, wherever
in the queue it is.

So two things happen:

* An area queued fifth or later in the improvement queue is un-queued the
  next turn, and its place is free again.
* A place left as queued with no item (the queue was emptied when the planet
  changed hands, `0x6a2c40`) is freed.

**The port.** There is no such step: not in `governor.rs`, `zoning.rs` or the
planet AI in `ai.rs`, and "The run" in
[`planet-governor.md`](../reverse-engineering/planet-governor.md) does not
list the call. An area queued fifth or later stays queued. A place left
queued after `breakaway.rs` empties the queues stays queued, and it counts
against its region (`zoning::planned_in`). (When an item is taken out of the
queue or cannot be built, the port does free its place, `zoning::unqueue`,
as the original's `0x6ae580`.)

**Not measured.** How often a queue holds more than four items. The governor
keeps to about three, so this is mostly a person's long queues. It can be
checked in the original in one turn: queue six areas on one planet and end
the turn.

### 3. A dead empire's held regions go back to the planet's owner (`0x6a56f0`, rating 3)

**The original.** Planet slot 314 (`+0x4e8`) takes an empire. Every region of
the planet held by that empire is handed to the planet's owner (region slot
26, `0x6bca90`, which leaves it at Unrest2). The chain: an empire's death
(`0x4ae1b0`) calls empire slot 125 (`0x676df0`) for each sector; sector slot
79 (`0x6c4120`) goes through the sector's ground forces that stand on a
planet not the dead empire's, and calls this slot on that planet with the
dead empire.

**The port.** `state.rs::kill` does not touch regions or troops. A region the
dead empire held keeps `holder` until `breakaway.rs::clear_slot` runs, and
that runs only when the empire's slot is used again; it sets the holder to
none and leaves the unrest state. So after an empire dies in the middle of
an invasion, the regions it took on the other planet stay in its name and
never go back to the planet's owner.

### 4. The spending split's second give-up test (`0x69f350`, rating 3)

**The original.** Planet slot 244 (`+0x3d0`) answers how much the planet can
spend once pollution clean-up is paid for, counting the pollution that the
spending itself makes:

```
m = slot 246 - the four upkeep amounts at colony +0xa0 to +0xa6
d = planet +0x28 x mMaintAU / (1 + PolluCln)      cost of cleaning one unit
u = 0x69fef0                                      pollution per AU spent
a = people (+0x190) + mining (+0x198) + left over (+0xc8) - absorbed (+0x1a8)
b = 1 + u x d

a >= 0:  result = (m - a x d) / b
a <  0:  t = -a / u;  result = (m - t) / b + t
answer = the smaller of m and result
```

It answers 0 when `1 + PolluCln` is 0, and `m` when `d`, `u` or `b` is 0. Its
one caller on a planet is the planet AI's spending split (`0x64c910`), which
gives up, with every share 0, when the budget (slot 245) or this figure is
under 1.

**The port.** `spending_ai.rs::split_and_ask` tests the budget alone. The two
figures are nearly the same, so the answers differ only for a planet with a
budget of about 1 AU: the original sets every share to 0, the port splits
the 1 AU. [`planet-governor.md`](../reverse-engineering/planet-governor.md)
("Giving up") already names the test.

## Unsure

None.

## The 14 added functions

| Function | Answer |
|---|---|
| `0x4b6c80` | Covered. It is the combat scheduler's step for a player who has dropped out of a network game (called from `0x4c6ac0`, which also shows "has disconnected" and hands the empire to the computer). In the space phase it cedes and commits that player's undecided battles (`0x475350`); in the bombardment phase it runs the computer's attack for their planets (`0x475bd0`); in the ground phase it sets the defaults (`0x59be60`). In the port a dropped seat sends no orders and the turn plays the computer's choice. |
| `0x585500` | N/A. Start-up code for the planet screen's text keys. |
| `0x73e3f0` | N/A. A test panel of interface parts. |
| `0x4bc150` | N/A. The race picks screen's hover text. |
| `0x6c64c0` | Covered (`specials.rs`). A special found for the first time is marked, the finder is told `SpecialDiscovered`, and the special's own discovery step runs. |
| `0x6964d0` | N/A, never called. It is planet slot 207 (`+0x33c`); every call through `+0x33c` that was found is on an empire, where the slot is research points, and there is no direct call. |
| `0x6daf80`, `0x49e0c0`, `0x5b3170` | Covered (`command.rs`). The order dispatchers of a system (65, 75, 98), a task force (47, 64, 73, 77, 79, 86) and a relation (88 to 91). The port has a command for each order. |
| `0x5c6500` | N/A. Library code (a vector insert for the senate's records). |
| `0x68ee60`, `0x68f0d0` | N/A, not reached. The ruler's own modifier list is filled only by slot 25 (`0x68f0d0`), and its only caller is the `EvLdrMod` effect, which never finds its leader (original-bugs row 90). |
| `0x6c1990` | N/A. Region slot 43 answers a number that names the region (planet number x 256 + its place). It does not read the blockade mark. |
| `0x55d730` | N/A. It lists a technology's modifiers. Its callers are a planet sensor that is never called and the research funding step, which uses the list to erase tags from a list inside the military AI that nothing fills. |

## Possible bugs in the original

* **A dropped player's planets are bombarded again.** `0x4b6c80` runs the
  computer's attack (`0x475bd0`) for every bombardment row of the dropped
  player without asking whether the row is committed, as CEDE ALL does
  (original-bugs row 106). A planet the person had already attacked that
  turn is attacked once more. The port does not do this.
* **A military AI list is built and emptied but never filled.** The military
  AI holds a tag list at `+0x3c` (made in `0x623980`, freed in `0x623d50`).
  Research funding erases a newly funded technology's tags from it
  (`0x6242c0`), but no code was found that adds to it. It looks like a
  wish list of technologies that was never finished. No effect on a game.
* **The ruler's modifiers.** `0x68f0d0` can change a ruler's loyalty,
  ambition, luck and ability from an event, but the event's lookup never
  finds a leader (row 90, already listed), so the ruler's own list stays
  empty and `0x68ed50` and `0x68ee60` have nothing to give.

## Slips in our own write-ups

Found while reading. The four in the write-ups were corrected with row 9.94; the
`command.rs` comment was left, since the row changes no code.

* [`economy-turn.md`](../reverse-engineering/economy-turn.md), on blockades:
  it says the region reference `0x6c1990` reads the blockade mark. It does
  not; it answers the region's number.
* [`ai.md`](../reverse-engineering/ai.md) names a caller of `0x475bd0` at
  `0x4b6cef` as unread. It is inside `0x4b6c80` (above). The other caller,
  `0x4869b4`, is the CEDE ALL button (`0x486980`). Neither explains extra
  bombardment power.
* [`ships-and-task-forces.md`](../reverse-engineering/ships-and-task-forces.md)
  describes a "military area path" through `0x6964d0`. Nothing calls it.
* `command.rs`, the comment on `ScrapShips`: it gives order 75 for a system
  ship or an orbital. The original uses 75 for a system ship (`0x6db670`) and
  74 for an orbital, sent to the planet (`0x6ac880`).
* [`planet-governor.md`](../reverse-engineering/planet-governor.md), "The
  run": the call of planet slot `+0x390` (gap 2) is missing.

## Limits of this check

* **Space combat (39 functions).** Each has a verdict in one or two
  sentences, as asked; the battle work is set aside. The 22 marked Covered
  follow the section 8.1 rows: the port's battle (`battle.rs`) is its own
  model of the same rules, and these were not compared line by line.
* **"Nothing calls it".** A method is called through its slot, and every
  class uses the same slot offsets. Each call site found for an offset was
  judged by the object it is called on (an empire, a planet, an AI object).
  A call the search could not see (through a computed offset) would be
  missed.
* **`0x6a2740`.** It clears the empire's note of the planet with the Imperial
  Seat (empire `+0x1c`). What else reads that note was not traced; the port
  keeps no such note.
* **`0x55d730`.** That nothing fills the military AI's list rests on a search
  of the AI code (`0x61b000` to `0x65f000`) for the usual ways of addressing
  `+0x3c`; an unusual one would be missed.
