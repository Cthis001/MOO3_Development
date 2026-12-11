# Research in the fields of study (Ghidra pass 8)

How an empire's research points reach the fields of study each turn, and how
a field climbs its levels. Application projects (the individual
technologies) take what the fields leave over; they are described in
[`government-unrest-research.md`](government-unrest-research.md) and are not
ported yet. Where the points come from is in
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
* Points no field takes go to the application projects.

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
3. What is left goes to the application projects (`0x55e740` on each
   funded one).
4. Antaran techs `AntarX01` to `AntarX05` all known wins the game
   (`0x464dd0`); then new fields and projects open (`0x55b6a0`,
   `0x55ba30`).

## What is ported (`crates/moo3-sim/src/research.rs`)

* Rules in map order, level costs, a new empire's fields at level 1 and
  the game-start split.
* The school and field split with its spare-point rule and locks.
* Each turn, after the planets have bought research: the points flow into
  the fields along last turn's split; then AI empires split this turn's
  points with their sliders.

Not yet: application projects (where the leftover points go), the AI's
slider nudges, the research orders a person gives, field dependencies
(none in the shipped data) and the Antaran win.

## Open items

* Whether the original really leaves the Antaran field open from the start
  and splits the Energy school's points with it; the shipped data says so.
* `0x55d250` (subtracted from the game-start total) looks like it returns
  0; confirm.
