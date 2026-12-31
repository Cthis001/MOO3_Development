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
  sheet's note calls the luck the leader's lifespan. The picture and the
  icons are file names without their size (`EvonLeader04_`, then `LRG` or
  `SML`; `leader_space_`, then `lg` or `sm`). Species and race do not
  weigh in the hiring; the leader's name is drawn for them (step 3). One shipped item has no operator
  (`gTaxColl*.98`, `Cynoid 4`); the original's parser (`0x418560`) splits each
  item at `=` and refuses one with nothing after it, so the port skips it too.
- `EntourageLeaderProbabilities`: four chances, by how many entourage
  places are taken (0.1, 0.03, 0.02, 0.01 shipped).

An empire has four entourage jobs (empire `+0x23c`).

**Ageing.** At the start of the empire's turn (slot 44, `0x6736f0`) each
entourage job, from the last, runs its update (job slot 4, `0x68f970`):
the leader's slot 27 (`0x68e800`) takes one from its luck; below 0 the
leader dies (`LeaderDied` to a person) and the job drops it. One whose luck
is below -5 by then was struck down (`EvLdrMod`: an assassin or a random
event) and leaves without that line, as its empire has heard already
(`0x68e836`).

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
   `0x691b40` also names it (`0x640030`, see Names below). A person is
   told (`EntourageLeader`, `ENTLD001` to `ENTLD003`, with the leader as
   a link). The random event that sends a leader hires the same way
   (slot 342) and tells the same.

**Effects.** An entourage leader's modifiers apply to its empire (leader
slot 24, `0x68e9e0`, through `tEntourageLeaderEffect`). The port adds them
to the empire's technology modifiers wherever those are read.

They go on the empire's list (`+0x50`) when empire slot 47 (`0x678210`) fills it:
after the orders (`0x4ac530`) and again in ageing (`0x4ac190`), there **before** slot 44
ages the entourage. Nothing fills it again until the next turn's orders. So

- a leader who dies, or whom an assassin or an event has struck down, still helps while
  the planets work that turn, though the save after it no longer has the leader;
- one hired at the turn's end counts from the next turn's orders on.

The port took a dead leader's effects away before the planets worked until network protocol
132, which cost an empire 3 to 14% of its gross product for that turn
([plan](../plans/computer-product.md)).

**How often.** 200 games of the port from one turn-2 save of the
original's, by seed, to turn 27: 10 with no leader hired, 116 with one, 60
with two, 14 with three. The first came on turn 3 in 22 of them. The
chances alone predict about 186 games of 200 with a leader; there were 190.
So the offers seen in the original on turns 3 and 22 are ordinary luck.

**The LEADERS tab** (`Leaders_Screen`, filled by `0x444da0`). Its list
`leaInfSR` holds a `Leader_Record` (165 by 154) for each entourage place
with a leader, in order, two to a row, 13 apart across and 9 down
(`AUTOSTCK`: the byte at `+0x30` sets across first, `+0x32` is the gap
down and `+0x34` the gap across; `0x711f30`). The first is picked
(`0x444ef0`). The header is `LDRSCOUN` with the count, or `LDRSPHCO`.

- A record (`0x444290`): the small portrait (`leaRePic`), the name
  (`leaReNam`) and up to three small icons (`leaReIc0` to `2`). Its tile
  (`leaRecIB`) is `c4iii_wb_1pb` when picked, `c4vii_wb_1pb` when not;
  with a dismissal ordered `c4x2_1pb` and `c4black_wb_2pb`.
- SELECTED LEADER INFO (`0x4444f0`): the large portrait, the name, each
  bonus's large icon and words (columns 4 to 9), with the box
  `c4black_wb_2pb` round the words only where there are some, and the
  description (column 1) with the name as `%Value1%`.
- DISMISS SELECTED LEADER, or a double click, marks the picked leader to
  be dismissed or takes the mark back (`0x4440e0`, `0x443ae0`; the button
  reads `LDRSDISL` or `LDRSDISC`), and is greyed with an empty council.

The port draws all of this (`personnel::council`, `leader_record`,
`leader_details`) but the dismissal: the game rules have no such order
yet, so the button does nothing.

## Jobs

A job's id (`0x68fbe0`) packs the empire (bits 26 to 31), the job's
class (bits 23 to 25, from the table at `0x929798` by kind) and a detail
(the planet, sector or slot). `0x68fb70` turns the class into the job
kind that picks a leader's ability table: classes 0 to 3 are Admin, 6
HallsofPower, 4 Diplomatic, 5 Military.

The empire makes its jobs when it is set up (`0x6714a0`): the ruler
(kind `0x2c`, class 0 by the table, at `+0x20`; see "The ruler's table" below), kind `0x2b` (`+0x238`), `0x27`, six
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
rolled. Job `0x2b` reads the Admin table. A planet's job reads
`HallsofPower`; its leader's ability helps it keep what it cannot pay for
([`economy-turn.md`](economy-turn.md), "Scrapping what cannot be paid
for").

Every other job gets a plain leader the same way: the AI's ministries
send order 83 for their own jobs (the shared AI slot 2), and a task
force's leader is made when it is given a mission (message `0x2f`,
`0x49e0c0`, through `0x6908a0`). Plain leaders give no modifiers (slots
23 and 24 do nothing), so they change nothing in the economy; what reads
their ability (combat, the AI) is for those items.

## The empire's other jobs (ported 2026-12-18)

The empire makes these jobs when it is set up (`0x6714a0`), besides the
ruler (`0x2c`, `+0x20`) and the second leader (`0x2b`, `+0x238`). Each
job's ability table comes from its kind's class (`0x929798`, 47 entries)
through `0x68fb70`:

| Where | Kinds | Read by | Class | Table | Filled by (order 83 from slot 1) |
|---|---|---|---|---|---|
| `+0x24c` | `0x27` | empire slot 172 | 6 | HallsofPower | `tAITerritorialAdministration` |
| `+0x254` list (`0x9262e0`) | `0x26` government offices, `0x21`, `0x14`, `0x12`, `0x05`, `0x03` | slot 173 with 0 to 5 | 2 | Admin | administration (`0x65e4f0`) job 0; research 1, statistics 2, budget 3, commerce 4, societal relations 5 |
| `+0x260` list | `0x25`, `0x1b`, `0x1c` | slot 176 with 0 to 2 | 4 | Diplomatic | `tAIMilitary` (job 0 through its slot 18) |
| office `+0x68` (`0x9287e8`, office made by `0x689270` at empire `+0x26c`) | `0x20` internal security, `0x1f`, `0x11`, `0x10`, `0x0f`, `0x0d`, `0x04` | slot 174 with 0 to 6 | 3 | Admin | security (`0x65bfd0`) jobs 0 and 3, its censor 2 and personnel 6; intelligence (`0x6230a0`) 1, 4 and 5 |

`tAIEmpire` slot 1 (`0x61e0b0`) checks the ruler and job `0x2b`, then
runs slot 1 of the foreign office, the military, the territorial
administration and the administration, which runs its six ministries'.
Each sends order 83 (AI slot 2, `0x61b190`) for a job of its own with
nobody in it, and the job answers message `0x53` with a plain leader
(`0x6907f0`). A plain leader rolls nothing, so the order of the jobs does
not matter. The port fills them all where it fills job `0x2b`
(`leaders::Jobs::fill`), and loads them from saves (the empire's
`leader_24c`, `leaders_254`, `leaders_260` and the office's seven). All
1615 plain leaders in the install's saves have the ability and luck the
port gives them. The foreign office's own jobs (its object's `+0x8` and
`+0xc`, and one per known empire) are not read by anything ported and
are not kept.

**What reads them.** A plain leader (`tLeaderFB`) answers 0 for slots 13
and 14 (type and nature) and its ability for slot 19.

* The spy office's edge (`0x689600`): the owner's `SpOff` plus the
  leader in its office job 1 (slot 174 with 1), less each other empire's
  `SpDef` plus the leader in its office job 0 (slot 174 with 0). A
  leader counts `0x6d2390` by its type and `0x6d23c0` by its nature, both
  reading `CompCivSpyMod` from `SpyMissionDieMods.txt` (spy rules
  `+0x108`: row 0 Offensive for the owner, row 1 Defensive; types are
  columns 0 to 8, natures 9 to 16; a type past 8 or nature past 7 counts
  0). A plain leader reads columns 0 and 9, which are 0 in both shipped
  rows, so the edge does not change with the install's rules.
* The cover-up (`0x68a790`): the target's internal security leader
  (office job 0) and the owner's government offices leader (home job 0);
  see [`spies.md`](spies.md), "The cover-up".

**The ruler's table** (plan 9.35). `0x929798` gives kind `0x2c` class 0,
which is Admin, and `0x6908f0` reads the job's kind (`0x6916b0` on the
job) as the plain leaders do. The port rolled rulers with the Diplomatic
table until then. It made no difference: `AbilityModGovAdmin`,
`…HallsofPower` and `…Diplomatic` hold the same numbers, and clout is
dropped. Open: replaying the original's generator from every possible
three seeds does not give a saved Meklar or Cynoid ruler's name (fixed
draws) at any of the first 60 draws, so the names may not come from the
ruler's stream.

## Names

A ruler's names come from `wsLeaderNames.txt` in `MiscText.mob`
(UTF-16, the same `\*KEY value` lines as the string tables). The
generator object (`tAINameGenImp`, built by `0x63c5f0`, loaded by
`0x63dae0`) reads the lists: `PREFIXES` (`FSTNAM`, `LSTNAM`), `SUFFIXES`
(the keys `00` to `96`: species family times ten plus the race number in
the family), `VOWELS`, `CONSONTS`, `DIGITS`, `HYPHEN`, `APSTRPHE`, which
keys force a vowel in the first two letters, a hyphen or an apostrophe
(`FRCEVOW1/2`, `FRCEHYP1/2`, `FRCEAPO1/2`, first and last names),
`TITLENAM`, `NICKNAME` and `MONIKER` (split on commas but not trimmed),
and `MAXCHARS` (20, kept at the generator's `+0x38`; -1 is no limit; only
entourage leaders are held to it). Items are split on commas
and trimmed of spaces.

**Learning.** For each key, `0x63f300` (first names) and `0x63f720` (last
names) go through the names in `FSTNAMnn` and `LSTNAMnn` and count, per key
and per first or last: each length (a byte that wraps), each first letter
and each letter pair (16-bit counts; `0x63cf70`); and, by length, the
apostrophe count and places of each name that has any, the same for
hyphens, and the vowel count (ignoring case) of each name that has any.
The Psilons' last names (`02`) are not learned: they are kept whole, as
written (`of Geometry`).

**A name** (`0x63eb00` first, `0x63ed20` last). The species and race are
folded first (`0x63d240`: a race beyond its family's count becomes 0; an
unknown family, and the New Orions' 19, become `00`). Then by key:

* `30`, `31` (Meklar, Cynoids): the first name is a pattern (`0x63fc40`):
  two consonants, the hyphen, three digits, the hyphen, a consonant, two
  vowels, a consonant, each a roll of 0 to the list's count, excluded;
  then capitals (`ZZ-655-KAIL`). No last name.
* `90` to `96`: fixed names (`Minax`, `Loknar`, `Karae`, `Ree'hal`,
  `Maeghan`, `Arrlaan`, `Cha`; last `Ch'Therion`, none, `Othohr`, `Syn`,
  `Terron`, none, `Hode'`).
* last name for `02`: a roll of 0 to count - 1, excluded, so the list's
  last entry never comes up.
* otherwise `0x63e700` grows one: a length (`0x63da00`), a first letter
  (`0x63e7f0`), then next letters (`0x63e900`) until the length is reached.
  Each is a roll of 1 to the total, taking the first entry, in key order,
  whose running total reaches it; a letter with no next letters stops the
  try (-999) and the try is thrown away. With the vowel rule, a name whose
  first two letters have no vowel stops there and goes to the checks as
  it is. A try that ran to its end must pass `0x63fd30`, or it starts over:
  * no letter three times running (twice at the very start), ignoring case
    (`0x63d1a0`);
  * if the key forces apostrophes or the name has any: one learned count
    for the name's length, weighted by the counts themselves (the roll is
    1 to their sum), must equal the name's (`0x63d2d0`), and the last
    apostrophe must sit at a learned place for that length (`0x63d430`);
    a length with no list fails;
  * hyphens the same (`0x63d520`, `0x63d680`), except that the roll's
    total is only the list's last count;
  * the vowel count the same way (`0x63d770`, last count as the total).

Then a nickname (`0x63ecc0`: a roll over `NICKNAME`, in quotes) and a
title (`0x63ef20`: a roll over `TITLENAM`). `0x6908f0` draws all four on
the ruler's stream between the clout roll and the four stats, so the
names change the stats that follow.

**Entourage leaders** (`0x640030`, `0x63ef70`): a first and a last name
of the leader's own species and race with a space between, drawn again
until it is no longer than `MAXCHARS`. A race with no last names (Meklar)
leaves the space at the end. The draws are on the leaders' own random
stream (`0x95f908`), not the game's. The port (`leaders::christen`) uses a
stream of its own too, so names do not move the game's dice, and does not
hash the name. A leader from a save keeps its saved name.

The port is `moo3_sim::names` (`NameRules::learn`, `NameRules::leader`),
with the lists from `Install::leader_names`. The original tries until a
name passes; the port stops after 10,000 tries and keeps the last. With no
name lists (synthetic rules) there are no names and no draws, so the
synthetic golden hash is unchanged; on the real install the headless state
hash changed (`1899fd96b4e59cd9` for galaxy D, 2 turns, then; it has moved since with later hashed fields). The client shows
the first and last name on the personnel screen.

The port runs the AI's check for every empire at the start of each turn,
so every empire has a ruler and a plain leader from its first turn. The
seeds come from the port's own stream, and the ruler's rolls from a
stream started from the seeds.

## Leader stats tables

`LeaderBonus.txt` (`0x691710`) has `LeaderStats` (43 personality
columns by 26 rows of diplomacy and research effects), `StyleChangeUp`
and `StyleChangeDown` (read by `0x6919b0`, which rolls whether a change
in luck moves the style), and `LeaderStatMults`. No reader of
`LeaderStats` or `LeaderStatMults` was found besides the loader, and a
second search (9.38) found none either. `0x6919b0` is called only by
leader slot 36 (`0x68ef60`), and no caller of that slot was found, so a
leader's style never changes. One cell of `LeaderStats`, "This Means War" of
an erratic leader, says `(-2:2)`, which the reader takes for 22; nothing
comes of it.
