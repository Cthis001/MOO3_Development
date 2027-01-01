# Research in the fields of study (Ghidra pass 8)

How an empire's research points reach the fields of study each turn, how a
field climbs its levels, and how the application projects (the individual
technologies) open, overrun and complete. What a finished technology gives
the empire is in [`government-unrest-research.md`](government-unrest-research.md). Where the points come from is in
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
* Once a project is far enough along it can **overrun**: its cost grows by
  a rolled percentage. How far along is "far enough" depends on funding,
  slave oppression, how far its fields are behind and the empire's
  `TechOver` modifiers. On completion a share of the overrun points, plus
  any points over the cost, are paid into the project's fields.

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
(`"   Antar"`), and compare as one little-endian number (`0x45bf70`), so the
last letter counts most. The schools run EB, MC, EN, BS, PS, SS and the
fields SocSc, BioSc, Energ, MthCm, Antar, Const, Ecnmy. That order decides
who gets the spare points of a split, who fills first, and the order of
every walk over the technologies. A save of turn 1 holds all 516
technologies in it, and `BscSysMd` before `SWLEMMod` on all ten homeworlds.
`research::map_key` is this order (until 2026-12-24 the rules compared each
half from its first letter, which put the schools at BS, EB, EN, MC).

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
lists no dependencies, so every field opens at game start. The Antaran field
(in the Energy school, at a cost multiplier of 1000) is the exception: what
reads the table (`0x555690`) skips the row whose id is `Antar`, so the rules
have no such field, no empire ever has it and no save holds it. The Energy
school's points all go to `Energ`. Until 2026-12-31 (network protocol 135)
the port opened it to everyone, and it took about half of that school's points
for the whole game ([plan](../plans/late-technology.md)); now
`ResearchRules::opens` leaves it out.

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

**When (plan 9.65).** The points are last turn's: slot 77 (`0x673a20`) sets
them in the ageing, the diplomacy step adds to them, and this step spends
them before anything else in the empire's update (`0x4ac530`, just before
slot 78), after the modifier lists are filled again. The ageing comes
later, so a technology finished here already counts in the same turn's
production. The port ran the step after production, on that turn's own
points, until 2026-12-24; now `GameState::spend_research` does it here.
One turn on from the saves the fields' points add up to exactly the
original's on 42 of 44 empire turns (turns 196 to 200 of the KLACKON game)
and 115 of 142 (turns 66 to 79 of the long game, one pair of which is not a
turn apart); the rest are the dice of overruns and their bonus.

## Each empire's tech tree (`0x55a720`, at game start)

Run once for all empires from `0x55a610`, with a generator seeded from the
game's seed table, entry 0. Player slots are 1 to 31; slot 0 is not a
player and cannot win: it is the New Orions, our empire 0. It does not
roll, and every technology is in its tree (bit 0 is set on each one
(`0x55a720`), and is so in the autosaves; the port rolled for it before
pass 199).

1. For each technology in map order: one marked `KEEPTHIS` in its sort tags
   (67 in the shipped data) is in every tree. Otherwise, for each empire in
   slot order, `d100 < chance` puts it in that empire's tree (bit `slot` of
   `+0x1e8`). The chance is the race's `Techs` column (66 for most races)
   plus its `TechKnow` modifiers, which come from the race's
   `RaceCreativity` pick: Original 24, Adaptive 16, Normal 8, Imitative 0.
2. A weapon modification (`ShWepMod`) with an `InfoWeap` value leaves the
   tree of every empire that has no weapon (`ShWepSys`) with that value in
   its tree, even when it is marked `KEEPTHIS`. Ported in pass 199; the
   tag's halves were swapped here before, and the step was thought to do
   nothing. The autosaves agree for all 96 modifications.
3. Each technology keeps a copy of its requirement list per slot
   (`+0x50 + slot x 12`). When any required level is above 0, the first
   requirement's level is moved for each of the 32 slots, in slot order,
   by a roll of 1 to 3, minus 2: so by -1, 0 or +1. The result is at least
   0 and, unless it is 80 or more, at most 50.

Six of the technologies that are rolled need no research, so an empire knows them on turn 1 or never: `VLtArmor`,
`LitArmor`, `ECM_1`, `ECCM_1`, `SpinlMnt` and `FtrWpn07`. Players roll like computers. 145 new games of the original and
1,600 of the port agree race by race ([figures](../plans/starting-technologies.md)).

## Application projects

A project (`tApplicationResearchProgress`, made by `0x55e400`) holds, for
one empire and one technology: `+04` empire, `+08` cost, `+0c` share a turn
in percent, `+10` points a turn at full funding, `+14` funding level,
`+18` points a turn, `+1c` points so far, `+20` overrun total, `+24`
overrun count, `+28` overrun roll, `+30` the same as fixed point, `+38` the turns it is said to need, `+3c`
turns, `+48` a roll for them, `+50` technology id, `+58` state.

### Where a technology stands (`0x55b800`, allowance 5)

* A project already available (2) or known (3) keeps its state.
* Not in the empire's tree: 0.
* Otherwise, over the empire's requirement list: a field the empire does
  not have gives 0. No empire has the Antaran field, so `AntarX01` to
  `AntarX05` (which the New Orions are given, `new-orions.md`) never open
  here, whatever level their tree copy rolled (it can roll to 0,
  which would otherwise mean known from the start); an artifact is the
  only way in (`antarans.md`). The port missed this until the autosaves
  showed six empires learning Antaran technologies on their first turn. Levels of 0 are skipped. Any level above 0 means it is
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

1. A value from 1 to 12 less half the ability of the empire's research
   leader (its job of kind `0x21`, slot `0x2b4(1)`; 0 with nobody there), used
   only for the turns it is said to need (below).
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
everything back to 0; only after an overrun, a new project's cost, a new share
and a new overrun roll, in that order, and the overruns forgotten:
`Project::kill`). It comes on the research turn after a cancel.
Level 1 (cancel) stops it. Any other level, from 0, recomputes `+10`, and
sets `+18 = cost x share x funding% / 10000` (unsigned 32-bit), with the
funding table 0, 0, 25, 50, 75, 100, 125.

### The turns it is said to need (`0x560c50`)

    max(1, ceil((roll - 3) + 10000 x (cost - points) / (cost x share x funding%)))

and 1,000 at funding level 0 or 1. The second term is right to within a turn; the
roll is the project's own (`+48`), made with it and kept for life. So the figure
is up to 9 turns too many or 2 too few, always by as much, and falls by one a turn
like a true one ([original-bugs.md](../original-bugs.md)). QA's Trilarian turn 41
save shows 8, 10 and 14 for 1, 1 and 5 turns; the KLACKON turn 200 save's only
project has a 3, and its 8 is right.

It is worked out when a project is made, funded and after each turn, and kept at
`+38`. Who shows it:

* RESEARCH ITEMS on the Technology screen (`0x459776`), worked out anew.
* The SitRep's `TechOverrun` line, from `+38` (`0x55e852`), 0 for one that finished.
* The SitRep's line for sabotage (`0x55fda1`), from `+38`: sabotage adds half the
  cost and does not work it out again, so the line has the turns from before.
* An older funding dialog (`0x4e3b70`, `0x4e4090`, `0x4e4180`), not looked into.

UPCOMING POSSIBILITIES and the encyclopedia show no turns: nothing there calls it
or reads `+38`.

**Checked** against the `+38` in the original's own saves
(`saved_projects_need_the_turns_the_original_says`).

**In the port** it is `Project::turns_left`, with `Project::slack` the roll: read
from the original's saves, and for a new project taken beside the game's dice
(`GameRng::aside`), so that no other roll moves. No rule reads it, so it is not in
the state hash. A game of version 1.3 makes the roll and leaves it out of the figure.

### Each turn (`0x55e740`)

For each project with a funding level, in technology order: a cancelled one
is killed; one with no cost or no rate does nothing. Otherwise:

1. The turn count goes up and `points += rate`.
2. The overrun point (`0x560240`): the first `ProjectOverrun` row whose key
   is above `TechOver + overrun roll` (else the last row) gives a share of
   the cost (`+30`).
3. If `points / cost` (fixed point) is above that share, and the share is
   above 0, the project overruns (below), and the discovery flag (`+40`) is
   rolled.
4. If `points >= cost` the project completes (`0x55ec90`). Otherwise, at
   90% or more, a `TechPrototype` report is posted (no effect on play):
   `cost * 9 / 10 <= points` (unsigned), through `0x55e910`, which posts
   only for the local player. It is posted every turn the project stays
   in that band. The port raises it for every empire (plan 8.6).

### The overrun score (`TechOver`, `0x560320`)

An integer, the sum of:

* the funding level's `Fundlevel` `Overrun` (`+0x50[level]`): real data
  0, 0, -3, -2, -1, 0, 10, so crash funding overruns sooner;
* `Oppressometer` `Default1` x the empire's slave oppression (empire slot
  `0x190`, `+0x204`);
* `Ability` `Default1` x 5;
* for the first and the second requirement, `Overrequired Primary` (or
  `Secondary`) x how many levels the empire's field is short of it,
  subtracted. The shortfall is signed and capped at 2 (`0x90e1e4`,
  `0x90e1e8`); a field ahead of the requirement makes it negative. A missing
  field or the Antaran field counts 0;
* the empire's own `TechOver` modifiers.

The empire's slave oppression is set at game start next to its oppression
(`0x685140`): `SlaveOppress` for its species family and government, where
`-1` means slaves are not allowed (flag `+0x1fc`) and counts as 0.

### An overrun (`0x55ffc0`)

1. `pct = progress x 100`, capped at 100. The first `OverrunAmount` row
   whose key is above `pct` (else the last) gives `[StartPercent,
   EndPercent]`; the roll in that range is the overrun size.
2. `extra = cost x roll / 100` (unsigned); the cost and the overrun total
   (`+20`) grow by it, and the overrun count (`+24`) goes up.
3. The share a turn is rolled again exactly as for a new project (divided by
   3 for `AntarX01` to `AntarX05`), and the full and current rates are
   recomputed.
4. The overrun roll becomes `max(0, d100 - Number Overruns Mod x
   overruns)` (`0x90e1e0` = 0), so each overrun makes the next one likelier
   to come early.

The discovery flag (`0x5601f0`) is `d100 + TechDisc < Discovery` (76), where
`TechDisc` is `Ability` `Default1` x 5 + `Oppressometer` `Default2` x slave
oppression + the empire's `TechDisc` modifiers. It only picks the wording of
the `TechOverrun` report.

### Completion (`0x55ec90`)

The project gets state 3, and funding and rates go to 0. Then:

* The first required field's "highest level needed" (`+0x11`) and its
  school's go up by how far the requirement is above it (not ported: only
  the research screen reads them).
* **Bonus**, only if the project overran. It uses a generator seeded from
  the empire's entry in the game's seed table, made fresh each time, so
  every completion rolls the same numbers.
  1. `key = max(0, (d100 + TechPosO) x overrun total / 100)`. `TechPosO` is
     `Ability` `Default2` x 5 + `Oppressometer` `Default3` x slave
     oppression + the empire's `TechPosO` modifiers.
  2. The first `OverrunBonus` row whose key is above it gives `Amount`. If
     none is, the second row is used, if there is one.
  3. `bonus = trunc(Amount x overrun total)`.
  4. The points over the cost are `points - cost`.
  5. With two or more requirements, `min(d10, d10)` tenths of the bonus go
     to the first field and the rest to the second. Then another
     `min(d10, d10)` tenths of the points over the cost go to the second
     field and the rest to the first. With one requirement, the first field
     gets both.
  6. Each share is added to that field's points so far (`0x55e2c0`, field
     `+18`), unless the field is the Antaran one. A field can gain its next
     level sooner this way.
* The technology's effects go into the empire's modifiers (below).

### What a finished technology gives (`0x55ec90`, the end)

Technologies known at game start go through the same code (`0x55fdf0`
sets the points to the cost and calls `0x55ec90`), so their effects count
too.

* **`Achieve` technologies** (87 in the shipped data): every `Tag_Values`
  entry except `Cost`, `MinTurn`, `Employee`, `CollatSz`, `CollatDs` and
  `CollatCl` is added to the empire's modifier list (empire slot `0x280`).
  These are the economy and government effects: `ManuConv`, `OverProd`,
  `OverRsch`, `ReseaEff`, `HFofGovt`, `MnMaxPop`, `mPopGrow`, spy values
  and so on.
* **Every other technology** (ship parts, buildings, ground units): its
  `Global_Tags` are added the same way. Only ten have any (`DlayTech`).
  Ground unit technologies also raise the empire's best known infantry
  weapon, shield, armour and armour level (`InfoGdWp`, `InfoGdSh`,
  `InfoGdAM`, `InfoGdAL`, rounded; their halves were swapped here before
  pass 197). See "Ground equipment" in `ground-combat.md`.
* **`=` entries**: if the list already has an `=` entry of the same tag, no
  new entry is added; the old one takes the new value if it is better. A
  tag is better higher when its `UpOrDown` in `Modifiers.txt` (`Modifier
  Scale`) is `+`, or when the tag is not listed (`0x418f90`); for `-` and
  `!` lower is better. The entry also records which technology set it.

Where the effects are read in our port: the economy turn adds them to the
race's modifiers for every planet the empire owns, and the planet's
research price level (slot 368) is `round(OverRsch)` from that list. The
research scores (`TechOver`, `TechDisc`, `TechPosO`) read them too.

## Research orders (`tEmpire` order dispatcher `0x674c30`)

| Order | Arguments | What it does | Our command |
|---|---|---|---|
| 18 | technology, level | Finds the empire's project for the technology and sets its funding (`0x55fba0`) | `SetResearchFunding` |
| 57 | school, slider, flag | `0x55c930(empire, school, slider, total, flag)` | `SetSchoolSlider` |
| 58 | field, slider, flag | `0x55c240`, then `0x55c350` for the field's school | `SetFieldSlider` |
| 93 | total | `0x55c930(empire, 0, 0, 0, total, 0)`: split `total` again with the current sliders, as the AI does | not ported |

**With the flag set**, 57 and 58 only write the slider (`+09` for a
school, `+1c` for a field) and split nothing.

**Without it:**

* The sliders are loaded into the slider helper. A school's sliders are
  always loaded. A field's are loaded only when they add up to 100;
  otherwise they start even.
* `0x58c5f0` sets the one slider and moves the others so they still add up
  to 100:
  * Locked sliders keep their values, and the new value is capped at what
    they leave.
  * The difference is spread one point at a time over the other unlocked
    sliders in order, taking only from those above 0. Every round, and
    every call, starts at the first; schools go in the map's order (EB, MC,
    EN, BS, PS, SS).
  * Whatever cannot be spread goes back to the slider being set.
* The points are split again as in "Splitting the points".
  * A school order splits the points the schools already had (`0x55d310`
    adds up their allocations), and then each school's points across its
    fields.
  * A field order splits its school's allocation.
  * The slider that was set gets none of the spare points.

Nothing in the orders sets a lock, so a game started in our port has none;
those in an original save are read and kept.

**The RESEARCH tab's sliders** (read 2026-12-24 for QA's 140 per cent):

* Opening the screen (`0x45b860`) copies the sliders and locks into a slider
  helper at `0x9e38bc`. Everything on the tab works on that copy and
  `0x458180` draws all six lines from it.
* **Arrows** (`0x458440`): the current value plus the button's own (-1 or +1 in
  the layout), kept in 0 to 100, through `0x58c5f0`. Ctrl and Shift change
  nothing. It steps on the press, again after 1.0 s, then once a frame (the
  layout's repeat gap is 0.0). The arrows are off only while the empire's
  research points (`+0x110`) are 0; a locked school's own still work.
* So seven single presses up on EB from the even start take all seven points
  from MC: 24, 10, 17, 17, 16, 16.
* **Thumb** (`0x458320`): on release, `trunc((left + 7) / 74 x 100)`. While it is
  held only the thumb and the green go with the pointer, by its whole pixels
  from `share x 0.74 - 7`; the per cent and the other schools wait. A press on
  the track moves it 5 pixels towards the pointer (6.757 of a hundred, so +6 or
  -7), again after 0.5 s and then every 0.1 s until it is under the pointer.
  A step past 0 or 100 is not made. A locked school's own thumb works.
* **Lock** (`0x458560`): toggled in the copy and written straight to the
  school's `+08`, without an order and without a limit on how many. No order
  carries it, so other machines of a network game would not hear of it; the
  port's has one (`SetSchoolLock`).
* Lock, arrows and thumb are all off while the research points are 0
  (`0x459181`).
* **Closing** (`0x45bae0`) sends order 57 for all six schools in list order,
  flag 0, changed or not. Each rebalances the others again, so the game can
  keep other shares than the tab showed (original-bugs.md).

The port does the same (`main_screen::move_school`, `school_orders`), but sends
the six orders only when an arrow was pressed, and also when the turn ends with
the screen open. It takes a frame as 33 ms. In a game of version 1.3 the six orders
only write the shares (flag 1), and order 93 then splits the turn's points by them, so
the game keeps what the tab showed.

Our port accepts funding orders only for projects being researched (state
2). The original funds whatever project it finds, but its screen only
offers those. A slider above 100 is refused.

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
  turn's progress, overruns, the discovery flag, completion and the bonus
  paid to the fields.
* Slave oppression at game start. `TechOver`, `TechDisc` and `TechPosO`
  modifiers come from the race's own list, its creativity pick and its
  known technologies; the original's empire list also holds government
  modifiers.
* A known technology's effects, with the `=` rule, read by the economy
  and by research.
* A person's research orders: funding, and school and field sliders.

On real data (cluster galaxy, 300 turns), one empire has 16 projects that
overran 21 times, adding 763 points of cost. With technology effects in
play, another empire's research at turn 300 is 341 points a turn instead of
169, and its gross product 3818 instead of 2203: by then it knows
`OverRsch` 1 and `ManuConv` 2.

Population growth and limits also read the list (`MaxPop`, `MnMaxPop`,
`mPopGrow`, `StrvRate`), with the race's own modifiers; on real data the
homeworlds hold 141 people at turn 30 instead of 131.

The AI's slider nudges and order 93 are ported (see
[`ai.md`](ai.md)). Since ported (rechecked in plan 9.1): the best known
ground unit equipment levels (`InfoGdWp`, `InfoGdSh`, `InfoGdAM`,
`InfoGdAL`; `research.rs`, pass 197); the AI's funding choices (the
research requests' lottery and goal, `research_requests.rs`, `ai::research`);
each field's "highest level" counter (`research::Field::highest`);
technologies given by events (`EvResApp`, `events.rs`) and by Antaran
artifacts (`0x55d5a0`, `antarans.rs`); and the Antaran win
(`victory::kind::ANTARAN`). Field dependencies need nothing: the shipped
data has none. Our random numbers come from our own streams, so the same
seed does not give the original's tree or rolls.

## Open items

* `0x55d250` (subtracted from the game-start total) looks like it returns
  0; confirm.
