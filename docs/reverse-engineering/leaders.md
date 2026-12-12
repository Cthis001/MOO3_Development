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

## Jobs

A job's id (`0x68fbe0`) packs the empire (bits 26 to 31), the job's
class (bits 23 to 25, from the table at `0x929798` by kind) and a detail
(the planet, sector or slot). `0x68fb70` turns the class into the job
kind that picks a leader's ability table: classes 0 to 3 are Admin, 6
HallsofPower, 4 Diplomatic, 5 Military.

The empire makes its jobs when it is set up (`0x6714a0`): the ruler
(kind `0x2c`, class 4, at `+0x20`), kind `0x2b` (`+0x238`), `0x27`, six
from the list at `0x9262e0` (`0x26 0x21 0x14 0x12 0x05 0x03`), `0x25`,
`0x1b` and `0x1c`. Planets (`0x693690`, kinds 7, `0x15`, `0x17`), task
forces, sectors and systems make theirs.

A job fills itself on messages (job slot 5, `0x68f9b0`): `0x52` rolls a
ruler from the message's three seeds (`0x6908f0`), `0x53` makes a plain
leader (`0x6907f0`), `0x2c` copies one, `0x0e` drops its leader.

## Rulers

Every empire's AI (`tAIEmpire`, made for people too) checks its jobs in
its turn (`0x61e0b0`):

- **No ruler:** it sends order 82 (`0x61e120`) to the ruler's job with
  three seeds, each 1 to 255 from the AI's random stream (`0x9d8ec8`).
- **Nobody in job `0x2b`:** it sends order 83 (AI slot 2, `0x61b190`).

**Rolling a ruler** (`0x6908f0`). With any seed above 0, the leader
stream (`0x95f908`) is reseeded from them. The weights read the job's
context (`0x6916b0`): its kind, and its empire's species family (`+0x80`),
government (`+0x90`) and oppression (`+0x200`). The social state is
always the first column (`-3`).

1. Type, nature, priority and style each come from a weighted pick
   (`0x690730`, `0x690390`): a roll of 1 to the total, landing in the
   option whose running total passes it. An option's weight
   (`0x691620`) is its `…Base` column for the species, plus its
   `…ModGov` column for the government, `…ModSocState` column 0 and
   `…ModOppressLeader` column for the oppression; at least 1. Columns
   are read by position, so `PersTypeModGov`'s two extra columns
   (`Kin-based`, `Group-based`) shift its governments by two.
2. Ability is a weighted pick over levels 0 to 10 (`0x690790`); a level's
   weight (`0x691660`) is `AbilityBase`, plus the government's column in
   the job kind's `AbilityModGov…` table, plus the social state and
   oppression columns; at least 1.
3. Clout is rolled the same way and dropped.
4. The names are drawn from `wsLeaderNames.txt` by a syllable generator
   (`tAINameGenerator`, `0x63eb00` and `0x63ed20`) on the same stream.
   Not ported yet; the port makes no draws here.
5. Ambition (`+0x9d`), loyalty (`+0x9e`), luck (`+0x06`) and persuasion
   (`+0x9c`), each the sum of five rolls of 1 to 20 (`0x690350`).

A ruler never ages (its slot 27 always keeps it). `LeadAmbi`, `LeadLoya`,
`LeadLuck`, `LeadAbil` and `LeadPers` modifiers change those stats (slot
25, `0x68f0d0`); other modifiers given to a ruler join its own list,
which it applies to its job's owner (slot 24, `0x68ee60`). Nothing gives
a ruler modifiers yet in the port.

**Plain leaders** (`tLeaderFB`, `0x6907f0`): ability is the level with
the highest weight (the first on a tie), luck is 50, and nothing is
rolled. Job `0x2b` reads the Admin table.

Every other job gets a plain leader the same way: the AI's ministries
send order 83 for their own jobs (the shared AI slot 2), and a task
force's leader is made when it is given a mission (message `0x2f`,
`0x49e0c0`, through `0x6908a0`). Plain leaders give no modifiers (slots
23 and 24 do nothing), so they change nothing in the economy; what reads
their ability (combat, the AI) is for those items.

## Names

A ruler's first and last names come from `wsLeaderNames.txt` in
`MiscText.mob` (UTF-16). Its `\*KEY` lines list prefixes, suffixes,
vowels, consonants, which name lists force a vowel, hyphen or
apostrophe, titles, a censor list, a 20-letter limit, and first and last
names per species and race (`FSTNAM00` for Humans; races 30 and 31 are
made from a fixed stem; 90 to 96 are fixed names such as `Loknar`). The
generator (`0x63eb00` first, `0x63ed20` last) builds new names letter by
letter from the lists (`0x63e700`). Not ported: the names are only shown,
so they come with the screens that show them (6.4).

The port runs the AI's check for every empire at the start of each turn,
so every empire has a ruler and a plain leader from its first turn. The
seeds come from the port's own stream, and the ruler's rolls from a
stream started from the seeds.

## Leader stats tables

`LeaderBonus.txt` (`0x691710`) has `LeaderStats` (43 personality
columns by 26 rows of diplomacy and research effects), `StyleChangeUp`
and `StyleChangeDown` (read by `0x6919b0`, which rolls whether a change
in luck moves the style), and `LeaderStatMults`. No reader of
`LeaderStats` or `LeaderStatMults` was found besides the loader; the
diplomacy pass (5.3) should look again.
