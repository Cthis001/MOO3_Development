# Leaders

Plan item 3.11. The port is `crates/moo3-sim/src/leaders.rs`; the data is
`moo3_data::rules::leader`. Addresses are in the GOG v1.25 `moo3.exe`.

## Classes

| Class | Vtable | What it is |
|---|---|---|
| `tLeaderBase` | `0x929600` | shared base (`0x68e680`): `+0x04` ability, `+0x06` luck, `+0x08`, `+0x0c` empire, `+0x10` job |
| `tLeaderMain` | `0x9294b8` | a generated leader with a personality (`0x68ebb0`, `0xac` bytes) |
| `tLeaderEntourage` | `0x92955c` | a leader from the entourage list (`0x68e760`, `0x78` bytes) |
| `tLeaderJob` | `0x929b1c` | a place a leader fills (`0x68f8b0`): `+0x04` owner, `+0x08` leader, `+0x0c` kind |

Jobs are made by planets, task forces, sectors and the empire. The
leader table (`0x6903d0`, kept at `0x9e3748`) holds the personality
weights and the entourage list; it seeds its own random stream
(`0x95f908`) from the game's.

## Entourage

`LeaderPersonality.txt`, read by `0x690d40`:

- `EntourageLeaderListb`: one row per leader. Columns: name, description,
  picture, modifiers (`0x418960`), three icons with their text, species
  (col 10) and race (col 11), `0xff` when empty, and `MinLuck` and
  `MaxLuck` (cols 12 and 13; 50 and `MinLuck + 50` when empty). The
  sheet's note calls the luck the leader's lifespan. Species and race are
  not read when hiring. One shipped item has no operator
  (`gTaxColl*.98`, `Cynoid 4`); the port skips it.
- `EntourageLeaderProbabilities`: four chances, by how many entourage
  places are taken (0.1, 0.03, 0.02, 0.01 shipped).

An empire has four entourage jobs (empire `+0x23c`).

**Ageing.** At the start of the empire's turn (slot 44, `0x6736f0`) each
entourage job, from the last, runs its update (job slot 4, `0x68f970`):
the leader's slot 27 (`0x68e800`) takes one from its luck; below 0 the
leader dies (`LeaderDied` to a person) and the job drops it.

**Hiring.** At the end of the empire's turn (slot 335, `0x673250`): count
the places with a leader; with fewer than 4, roll `0..1000` on the game's
random stream and hire if the roll is below `round(chance × 1000)` (slot
342, `0x673340`):

1. `0x691da0`: count the leaders this empire has not had (each leader
   keeps a bit per empire), roll among them, take that one and set its
   bit. Then roll a luck in `MinLuck..MaxLuck` and drop it.
2. The first place with no leader gets a job (`0x68fbe0`, kind `0x2a`)
   if it has none.
3. `0x691af0`, `0x691b40`: make the leader, with luck rolled in
   `MinLuck..MaxLuck` and the row's modifiers, and put it in the job.
   A person is told (`EntourageLeader`).

**Effects.** An entourage leader's modifiers apply to its empire (leader
slot 24, `0x68e9e0`, through `tEntourageLeaderEffect`). The port adds them
to the empire's technology modifiers wherever those are read.

## Main leaders

`0x6908f0` makes a `tLeaderMain` for a job: it rolls, by weights from the
personality tables, a type (9), nature (8), priority (11) and style (7),
and an ability and clout (11 each), from the empire's species,
government, social state and oppression (`0x6916b0`, weights summed by
`0x691620` and `0x691660`); a name from the race's name lists; and four
stats, each the sum of five rolls of 1 to 20 (`0x690350`). `LeadLuck` and
`LeadAbil` modifiers change luck and ability (slot 25, `0x68f3c0`). Not
ported yet.
