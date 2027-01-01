# Antaran expeditions and artifacts (pass 54)

Plan item 5.6. Ported in `crates/moo3-sim/src/antarans.rs`, with the table
in `crates/moo3-data/src/rules/antarans.rs` and the game's side in
`state.rs` (`send_expedition`, `expeditions`, `ExpeditionHost`).

## The table (`Antaran.txt`, `0x464530`)

`LotteryBalls` has a column per phase (destination, archeology, inbound)
and three rows: `StillSearching`, `Attrition` and `Success Ball
multiplier`. Every cell is read with `atoi`, column by column, into a map
keyed by the column number (`0x465060`). The keys the phases use
(`0x8fc4c0` to `0x8fc4e0`) are 0 for destination, 1 for archeology and 2
for inbound. Shipped: 800/100/1, 400/100/1, 250/35/1.

## The artifacts (`0x9e3788`, made by `0x464710`)

Five entries of `0x20` bytes: `+0` taken, `+8` the technology id
(`AntarX01` to `AntarX05`), `+0x14`/`+0x18` the empires that have it.

* `0x4648c0` picks one nobody has: it lists them and rolls `[0, n)` on the
  game's generator; `0xff`, with no roll, when none is left.
* `0x464d10(empire, k)` marks it taken. For an empire (below 32) it opens
  the technology (`0x55d5a0`: unless the empire's own list has it, adds it
  and calls `0x55d3c0(empire, tech, 2, 1)`, a project at full funding with
  a `TechProjectAvailable` report) and adds the empire to the artifact's
  list (`0x464ac0`; the local player's screen flag `+0xf4` is set to
  `k + 1`). `0xff` only marks it taken.
* Galaxy creation already takes some: each Antaran X special
  (`tSpecAntaranX`, made through `0x6c701c`) takes one with `0xff`, and
  the Guardian placement (`0x6c8710`, from `0x404780`) takes one for one
  of the Guardian planets, and each Guardian marks another as held by
  `0xff` without taking it
  ([planet-specials.md](planet-specials.md), the Guardian).
* Taking such a planet (`tSpecAntaranX` slots 2 and 3, `tSpecGuardian`
  slot 16, all through `0x6c5f30`/`0x6c62b0`) gives its artifact to the
  new owner and checks the win (`0x464dd0`): an empire knowing all five
  Antaran technologies wins (`0x4ae400`). That is plan item 5.7.

## Sending one (order 86)

Computer empires send theirs from their AI turn ([ai.md](ai.md),
"Antaran expeditions", pass 147).

Order 47 (`tFlotilla` case `0x2f`) gives a flotilla its task force job
(`+0x48`). Order 86 (case `0x56`), when there is one, makes an expedition
(`0x463040`, `0x1c` bytes) and hands it to the empire (slot `0x480`, the
list at `+0x274`); the flotilla's job is cleared and the flotilla marked
gone (`+0x50`). The expedition:

| Offset | What |
|---|---|
| `+0` | the task force job (its ships) |
| `+4` | phase: 0 travel, 1 destination, 2 archeology, 3 inbound |
| `+8` | finds in the archeology phase |
| `+0xc` | it has brought an artifact |
| `+0x10` | countdown (`0x463110`) |
| `+0x14` | the flotilla's star (`0x49cbc0`) |
| `+0x18` | its empire |

The countdown is 1 when the empire's `TransDim` equals 1. Otherwise it is
the smaller of the turns to two stars (`0x463110`, plan 9.35):

* the nearest **black hole** to the task force's star (star slot `0x5c`,
  true only for `tBlackHole`), if the galaxy has one;
* the star **farthest from Orion** (star 0).

Nearest and farthest go by the route tree (`0x6d4340` lists every star by
cost; `0x6d3520` with flags `0x15`): every lane, wormhole and off-road link,
known or not. A star none of them reaches stays at 1,000,000,000 and is
listed after the rest, by number. Black holes seldom have lanes, so the
"nearest" is usually the one with the lowest number and the farthest star the
last one without lanes. The turns (`0x49e090`, `0x6d4050`, flags 0) are at the task
force's speed, rounded up, by the lanes the empire knows or off them: a lane
it does not know costs what leaving the lanes costs, and where the links do no
better than the straight way, links and then a straight last leg are tried
(`0x6d32a0`). From a black hole's own system the countdown is 0, goes to -1
and never comes to 0 ([bug 163](../original-bugs.md)); so it does from the
farthest star. In a game of version 1.3 the port starts it at 1. In the port
`travel::expedition_turns`: the countdown is the save's for 23 of 25
expeditions sent in turns 30 to 99 of the long game.

In the long game's saves a computer empire has up to three out at once, with
countdowns that start as high as 90 or more turns.

The port marks the task force `expedition`: it is in no battle, does not
move, explores nothing and takes no orders, and its ships stay in its
rings.

## Each turn (`tEmpire` slot 354, `0x679770`)

Each of the empire's expeditions in order runs `0x464160`:

* Phase 0: the countdown goes down by one; at exactly 0 the phase is 1.
* Otherwise `0x463ce0` runs the phase's lottery and reports
  `AntaranExp1` to `AntaranExp9` to the local player.

The lottery (`0x463590`, `0x4637a0`, `0x4639b0`) builds the original's
plain weighted list (`0x409140` with the squared flag clear) with keys 0
(`StillSearching`), 1 (`Attrition`) and 2 (success), and in the inbound
phase key 3 at half the success balls (rounded down). Success is the
multiplier times the expedition's score, and only when `0x4648c0` finds an
artifact left: that check rolls for one and throws the result away. A
zero weight is not added. The draw (`0x420760`) rolls `[0, total)` and
walks the entries last added first. An empty list gives 0 with no roll.

| Phase | Key 1 | Key 2 | Key 3 |
|---|---|---|---|
| Destination | lose a ship | phase 2 | |
| Archeology | lose a ship | a find; the fifth makes it phase 3 | |
| Inbound | lose a ship | brings an artifact, once (`+0xc`); after that nothing | it comes home: its mission ends (`0x49a340`, ships back to the empire) |

Losing a ship (`0x49b760`) counts the ships in its three rings (`n`), rolls
`[0, n)`, takes that one out of the core, escort and picket rings in order
and destroys it. With none left the expedition is lost.

Then `0x679770` acts on what `0x464160` returned:

* Lost, or home after bringing one: the expedition is deleted.
* Brought one: `0x4648c0` picks a free artifact and the empire takes it.
* Home without one: the same, and the expedition is deleted, but only when
  an artifact was left; otherwise it stays (with no ships, so its next
  attrition loses it).

## The score (`0x463370`)

```
score = round(tech x AntarMod x 2 / (active + 1) + ships + leader)
```

* `tech`: over the fields whose school is `BS`, `PS` or `SS` (`EN` or `MC`
  inbound) that the empire has, the average of the field's `+11` byte
  (`0x463ea0`, `0x464020`); 1 when there are none. That byte starts at 1
  when the field opens (`0x55b6a0`) and completion raises it to the first
  requirement's level when that is higher (`0x55ee4d`); the port keeps it
  as `Field::highest`.
* `AntarMod`: the empire's modifier total; 1 when 0 or less (`0x6f4560`
  is `<=`).
* `active`: the empire's expeditions in phases 1 to 3.
* `ships`: in the destination phase the live ships (`0x49a540`); later each
  live ship's hull number plus one (`0x49b940`, `0x49f0f0`: the design's
  hull tech application, such as `TAHULL13`, digits 6 and 7). The port
  keeps it as `Design::hull_size`.
* `leader`: a byte from the task force leader (job `+0x5c`, slot `0x4c`).
  Task forces have no leaders in the port, so it is 0.

## Not ported

Nothing is left. What this list held:

* The Guardian's troops: it has none. `0x6c8710` gives each of its planets
  a system ship and no ground unit, and all 14 Guardian planets in three
  games' saves (turns 10, 100 and 197) have no ground force. Its ship
  fights as any ship does. (`OriGuardianCombat` is only the system ships'
  model name; see [planet-specials.md](planet-specials.md).)
* The local player's artifact screen flag (`0x9d8d94 +0xf4`, set to 1 to 5
  by `0x464ac0` the first time the player gets each artifact) picks the
  movie the turn ends with; the client plays it (`Hud::turn_movie`).
