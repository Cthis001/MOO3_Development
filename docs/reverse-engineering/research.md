# Research in the fields of study (Ghidra pass 8)

How an empire's research points reach the fields of study each turn, how a
field climbs its levels, and how the application projects (the individual
technologies) open and complete. Overruns and what a finished project
gives are in [`government-unrest-research.md`](government-unrest-research.md). Where the points come from is in
[`economy-turn.md`](economy-turn.md) ("Planet spending").

## TL;DR

* Research points (empire slot `0x33c`, the sum of what its planets bought)
  are split first across the six **schools**, then each school's part across
  its **fields**, by sliders that add up to 100. The split is in whole
  points a turn, fixed until it is split again.
* Each turn the points flow into the fields in map order, each field taking
  up to its share. A field gains a level when its points reach the cost;
  the next level costs `multiplier x base^(level + 1)` more.
* At game start all sliders are even and the split is made with the points
  in hand, which is 0. The AI splits again every turn with that turn's
  points; a person does it from the research screen with orders.
* Points no field takes are lost: `0x55e740` is handed the leftover but
  never reads it. Application projects gain a fixed share of their own cost
  each turn, whatever the empire's points; the fields only decide when a
  project opens.
* Each empire gets its own tech tree at game start: every technology not
  marked `KEEPTHIS` is left out with a chance, and the first field level
  each one needs moves by up to one level.

## Where it lives

The research manager (`DAT_009d9148 + 0x40`) holds the rules and, at
`+0x410`, one record per empire (`0x55a610` makes them at game start, one
per player slot):

| Offset | What |
|---|---|
| `+0x00` | number of schools |
| `+0x04` | the empire's schools (map, one 0x18-byte item each) |
| `+0x14` | the empire's fields (map, one 0x28-byte item each) |
| `+0x24` | the empire's application projects |
| `+0x30` | known technologies |

Rule maps on the manager: schools at `+0x3cc`, fields at `+0x3dc` (cost
multiplier at `+0x48`, exponent base at `+0x50`, school at `+0x30`,
dependencies at `+0x3c`/`+0x40`), applications at `+0x3fc`.

All these maps are keyed by the 8-byte id, right-aligned with spaces
(`"   Antar"`), and compare the last four bytes first, then the first four
(`0x45bf70`). So the schools run BS, EB, EN, MC, PS, SS and the fields
Ecnmy, BioSc, Energ, Antar, SocSc, Const, MthCm. That order decides who
gets the spare points of a split and who fills first.

School item: `+00` id, `+08` locked (bit 0), `+09` slider, `+0c` points a
turn.

Field item: `+00` id, `+0c` state (1 seen, 2 open), `+10` level, `+11`
flag, `+14` points needed, `+18` points so far, `+1c` slider, `+20` points
a turn, `+08` locked (bit 0).

## Opening fields (`0x55b6a0`, `0x55b580`)

A field the empire does not have yet is added when its dependencies allow:
state 2 when every dependency is met; 1 when the empire has every field
named and only the first dependency is short, by no more than the allowance
(5 from the callers); otherwise not added. A state-1 field
moves to 2 once its dependencies are met. The shipped `TechFields` table
lists no dependencies, so every field opens at game start, the Antaran
field included (in the Energy school, at a cost multiplier of 1000).

A new field starts at **level 1**, with 0 points, slider 0 and 0 points a
turn. Its cost is the cost of level 2.

## Level cost (`0x55b4b0`, `0x55b510`)

`cost(level) = round(1 x base x base ... (level times) x multiplier)`, with
each product floored in 48.16 fixed point and the result rounded half up.
`Research_Cost_Multiplier` and `Research_Cost_Exponent_Base` are read with
the game's decimal parser. For the shipped `Ecnmy` field (81.30081301,
1.318) level 2 costs 141.

Points needed (`+14`) and points so far (`+18`) are both running totals:
on reaching a level the field's level goes up by one and `cost(new level +
1)` is added to the points needed. Only one level a turn.

## Splitting the points (`0x55c930` for schools, `0x55c350` for fields)

Both follow the same steps, with the slider helper at `0x58c490`:

1. **Sliders.** Even sliders share 100 one point at a time from the first
   (`0x58c500`): six schools get 17, 17, 17, 17, 16, 16. The schools keep
   their current sliders except at game start. The fields of a school keep
   theirs only when they add up to exactly 100; otherwise they go back to
   even.
2. **Shares.** `share = total x slider / 100` in fixed point; each gets
   `trunc(share)` whole points a turn. A slider whose share is exactly 0 is
   set to 0 (for schools, only when the total is not 0).
3. **Spare points.** The fractions cut off are added up and rounded. While
   that is above 0, one point goes to whichever is furthest below its exact
   share (the first, on a tie), skipping locked ones, and the spare drops
   by one. The schools skip locked ones only while at most four are
   locked. For schools only, when nothing was handed out and the fractions
   add to 0 (all sliders 0), the whole total is handed out this way.
4. Each school's points are then split across its open fields the same
   way (step 1 to 3).

Callers:

* Game start (`0x4c62d0`): `0x55c930(empire, -1, -1, 0, research points -
  0x55d250(), 0)`, which resets the sliders to even. The empire's research
  points are 0 before its first turn, so every share is 0 and every field
  slider becomes 0.
* The AI (`tAIResearch`, `0x654ee0` then `0x6577a0`): every turn,
  `0x55c930(empire, 0, 0, 0, research points, 0)`, keeping its sliders.
  Since the field sliders are 0 after game start, they go back to even on
  the first AI split. The AI then nudges sliders with random rolls toward
  the fields its plans need (not ported).
* The research screen and its orders (`tEmpire_v1`, `0x674c30`): a person
  moves a slider or locks one (`0x55c240` for fields).

## Each turn (`0x55cf00`)

Called for every empire from `0x4ac530`, before the empire's own turn (which
runs the AI):

1. `points = max(0, research points)`.
2. For each field in map order with state 2, while points are left:
   `give = min(points, points a turn)`; the field's points go up and the
   empire's down by `give`. If the field's points reach the points needed,
   it gains a level (`TechTheoreticalComplete` for the local player) and
   the next level's cost is added.
3. Every project with a funding level runs a turn (`0x55e740`). The
   leftover points are passed in but not used.
4. Antaran techs `AntarX01` to `AntarX05` all known wins the game
   (`0x464dd0`); then new fields and projects open (`0x55b6a0`,
   `0x55ba30`).

## Each empire's tech tree (`0x55a720`, at game start)

Run once for all empires from `0x55a610`, with a generator seeded from the
game's seed table, entry 0. Player slots are 1 to 31; slot 0 is not a
player (it is skipped here and cannot win), so our empire `n` is slot
`n + 1`.

1. For each technology in map order: one marked `KEEPTHIS` in its sort tags
   (67 in the shipped data) is in every tree. Otherwise, for each empire in
   slot order, `d100 < chance` puts it in that empire's tree (bit `slot` of
   `+0x1e8`). The chance is the race's `Techs` column (66 for most races)
   plus its `TechKnow` modifiers, which come from the race's
   `RaceCreativity` pick: Original 24, Adaptive 16, Normal 8, Imitative 0.
2. A ship weapon pass removes weapon mods with a `WeapInfo` value no weapon
   system of the empire shares; no technology in the shipped data has
   `WeapInfo`, so it does nothing.
3. Each technology keeps a copy of its requirement list per slot
   (`+0x50 + slot x 12`). When any required level is above 0, the first
   requirement's level is moved for each of the 32 slots, in slot order,
   by a roll of 1 to 3, minus 2: so by -1, 0 or +1. The result is at least
   0 and, unless it is 80 or more, at most 50.

## Application projects

A project (`tApplicationResearchProgress`, made by `0x55e400`) holds, for
one empire and one technology: `+04` empire, `+08` cost, `+0c` share a turn
in percent, `+10` points a turn at full funding, `+14` funding level,
`+18` points a turn, `+1c` points so far, `+20` overrun total, `+24`
overrun count, `+28` overrun roll, `+30` the same as fixed point, `+3c`
turns, `+50` technology id, `+58` state.

### Where a technology stands (`0x55b800`, allowance 5)

* A project already available (2) or known (3) keeps its state.
* Not in the empire's tree: 0.
* Otherwise, over the empire's requirement list: a field the empire does
  not have gives 0. Levels of 0 are skipped. Any level above 0 means it is
  not known from the start. `short = level - field level`; any `short > 0`
  means it is not available; a first requirement short by more than the
  allowance means it is not even shown.
* Result: 3 when every level is 0 (known from the start), 2 when nothing
  is short, 1 when only shown, else 0.

### Opening projects (`0x55ba30`)

At game start (after the fields open) and at the end of every research
turn, for each technology in map order:

* No project yet and a state of 1 to 3: a project is made (`0x55d3c0`).
  State 3 completes it at once (points set to the cost, `0x55fdf0`). State
  2 funds it in full (`0x55fba0(5)`), with a `TechProjectAvailable` report.
* A project at state 1 whose technology is now at 2: state 2 and full
  funding.

Nobody has to choose: everything within reach is researched at full
funding. The AI and the player can change the funding level later.

### A new project (`0x55e400`)

Rolls come from the game's main generator, in this order:

1. A value from 1 to about 12 divided by an empire value, used only for the
   turns-left estimate on screen (`0x560c50`). Not ported.
2. **Cost** (`0x560e30` then `0x55b2b0`): for each requirement in the
   empire's list, the field's level cost `cost(level)` (as for field
   levels, but for that level, not the next) times `Primary Field Cost`
   (0.3) for the first and `Secondary Field Cost` (0.05) for the rest,
   added up in fixed point; 100 for a missing `Antar` field; rounded up
   (`0x6f3bb0`).
3. **Share a turn**: `d(lo .. hi)` with `lo = trunc(0.13 x 100)` and
   `hi = trunc(0.25 x 100)`. The shipped 0.13 is just under 13 in fixed
   point, so the roll is 12 to 25. `AntarX01` to `AntarX05` divide it by 3.
4. `+10 = cost x share / 100`.
5. **Overrun roll**, 1 to 100.

### Funding (`0x55fba0`)

Levels above 6 are taken as 6. Level 0 kills the project (`0x55fe20`:
everything back to 0, and after an overrun a new cost and new rolls).
Level 1 (cancel) stops it. Any other level, from 0, recomputes `+10`, and
sets `+18 = cost x share x funding% / 10000` (unsigned 32-bit), with the
funding table 0, 0, 25, 50, 75, 100, 125.

### Each turn (`0x55e740`)

For each project with a funding level, in technology order: a cancelled one
is killed; one with no cost or no rate does nothing. Otherwise the turn
count goes up and `points += rate`. Then the overrun check (see
`government-unrest-research.md`). If `points >= cost` the project
completes (`0x55ec90`): state 3, funding and rates 0.

On completion the empire also gets the technology's effects, the first
required field's "highest level needed" (`+0x11`) goes up, and any points
over the cost plus an overrun bonus pass to the next project in that field.

## What is ported (`crates/moo3-sim/src/research.rs`, `projects.rs`)

* Rules in map order, level costs, a new empire's fields at level 1 and
  the game-start split.
* The school and field split with its spare-point rule and locks.
* Each turn, after the planets have bought research: the points flow into
  the fields along last turn's split; then AI empires split this turn's
  points with their sliders.

* Each empire's tech tree at game start (`TechKnow` from the race's
  `RaceCreativity` pick and its own modifiers), the requirement shift, and
  the projects known and shown at game start.
* Project states, cost, share a turn, full funding when available, the
  turn's progress and completion.

Not yet: overruns and the completion bonus, a known technology's effects,
the AI's slider nudges and funding choices, the research orders a person
gives, field dependencies (none in the shipped data), technologies given
by events (`0x55d5a0`), and the Antaran win. Our random numbers come from
our own streams, so the same seed does not give the original's tree.

## Open items

* Whether the original really leaves the Antaran field open from the start
  and splits the Energy school's points with it; the shipped data says so.
* `0x55d250` (subtracted from the game-start total) looks like it returns
  0; confirm.
