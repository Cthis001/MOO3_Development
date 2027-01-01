# The original's saved games (pass 112)

Saves are `SaveGameFiles\*.gam`; autosaves are
`SaveGameFiles\AutoSaveHistory\AutoSave_%05d.gam` (`0x4b1390`, every
turn by default). The port reads them in `moo3_data::gam`; the
`gam_ls` example prints what it reads.

## The autosave (`0x4b1390`)

Traced 2026-12-24.

* **When.** Step 15 of a turn, after the turn number went up
  ([turn-and-multiplayer.md](turn-and-multiplayer.md)), and once as a new
  game is made, for turn 1 (`tGameStateMakeGame` slot 4, `0x4c68e0`, after
  the galaxy's first ageing). Loading writes none.
* **Who.** It does not ask whether the game is a network one: every machine
  writes its own.
* **How often.** `AutoSaveHistory\history.dat` holds three numbers with
  commas: the last turn saved, how many turns apart, how many to keep.
  `0x4b0140` makes the folder and the file (`0, 1, 5`) when missing. No
  screen changes them. `0x4b0410` reads them; with fewer than three
  numbers, or an interval of 0, there is no autosave. Otherwise a turn is
  saved when it divides by the interval.
* **What is cleared.** After writing, the file's first number becomes this
  turn, and `0x4b1190` deletes each autosave whose number is above it, or at
  or below it less interval times kept. So five are kept, and the first
  autosave of a new game (turn 1), or of an older save played on, deletes
  the later ones of the game before.
* **In the lists.** SAVE GAME and LOAD GAME both list `SaveGameFiles\*.gam`
  first, then the autosaves (`0x4b0ba0`). A network game's load takes
  autosaves too, by the prefix `AutoSaveHistory:` (`0x4a97b0`).

**In the port** (`moo3_client::saves::autosave`): the same, in the port's
saves folder, as `AutoSaveHistory/AutoSave_00010.moo3save` with a
`history.dat` of the same form. A save is the game's record with the
Master's notes seen. It is written after a turn played here, over the
network or by auto-run; a turn played again from the scheduler or a battle
overwrites it. Staged battles and games with no record have none. A failure
is printed and play goes on. Runs with no window (`--screenshot`) write
none unless `--menu` or `MOO3_SAVE_DIR` is given. LOAD GAME and the
multi-player RESUME GAME list them as `AutoSaveHistory:AutoSave_00010`,
after the player's own saves; SAVE GAME leaves them out, unlike the
original, since a save there goes to the player's own folder.

## Sections

`0x4b0630` builds the file in memory twice (once to measure it) through
`0x4afe90`, then writes it (`0x65fb50`). The file is a run of sections:
an 8-byte tag, a 4-byte big-endian size, then the section's bytes. The
tag is two four-letter codes (`'HEAD'`, `'R3SV'`) written as one 8-byte
number, so the file holds it back to front: `VS3RDAEH` is `HEADR3SV`.

`0x4afb30` registers each tag with a writer and a reader (`0x4afae0`).
In file order:

| Tag | Writer, reader | Holds |
|---|---|---|
| `HEADR3SV` | `0x4b15c0`, `0x4b19b0` | the header (below) |
| `SPECIESV` | `0x6c9b70`, `0x6c9ba0` | species |
| `POWERGSV` | `0x4ac940`, `0x4ac970` | power ratings |
| `GAMMGRSV` | `0x4aef00`, `0x4aef30` | the game state (`0x602950`, below) |
| `GALAXYSV` | `0x403b10`, `0x403be0` | stars, planets and the rest of the map |
| `PLAYERSV` | `0x6b40f0`, `0x6b4150` | each player and their empire |
| `TECHNOSV` | `0x4ac8e0`, `0x4ac910` | technology |
| `FRGNRLSV` | `0x5bea50`, `0x5beae0` | foreign relations |
| `ORNSENSV` | `0x5c1a20`, `0x5c1a50` | the Orion Senate |
| `LDRHSTSV` | `0x691e80`, `0x691fc0` | leader history |
| `ANTARXSV` | `0x5cf960`, `0x5cfad0` | the five Antaran artifacts: taken or not, technology, the slots that have it (255 for a Guardian's) |
| `EVENTSSV` | `0x6bb1b0`, `0x6bb230` | events |
| `NOSYNCSV` | `0x4ac9a0`, `0x4aca00` | data kept outside the turn hash |
| `MASTERSV` | `0x4ed720`, `0x4ed750` | the Master's notes the player has seen |
| `SITREPSV` | `0x588270`, `0x588430` | the situation report |

A Human game with eight computer players on a 150-star map is about
1.6 MB: the galaxy about 500 KB, the players 670 KB and technology
420 KB.

## Inside a section

Every object is written by its own code, field by field, with no
lengths or field names: numbers are big-endian (`0x6eb550` swaps),
fixed-point numbers 8 bytes (`0x6f4e00`; `0x10000` is 1), strings a
4-byte count of characters and that many UTF-16 big-endian characters
(`0x6e9510`). Each class's reader starts by skipping one byte, a version
byte (`0xc1` in most). A class's reader calls its parent's first, so an
empire's record is its player's (`0x60c970`), then `tEmpire` slot 73
(`0x677140`): `tPoliticalUnit` (`0x60d370`), the empire's own fields
(`0x5f2250`), then its child units, each a type byte and that unit's own
reader, until a byte `0xff`. Some fields are read only when the object
already has a part (a modifier list, a referenced object), so reading
a section in order needs every class it holds.

## The header (`0x4b1860`)

After the version byte: two integers (the turn, then 1), a string (the network
game's name, `GAME1516`; empty in a single-player save), six
settings copied to globals on load by `0x4b19b0` (`600, -1, 20`, two
bytes `1, 0`, `-1` in the samples), the ship style (`Classic_01`) and the
language (`English`), then a byte count of players and for each
(`0x602ce0`): a version byte, a byte (1), the race's tag (`RACE0000` for
Humans, `RACE1001` for the Eoladi), the race's name and the empire's
name. The New Orions are not listed.

The six settings, all traced now (plan 9.34):

| Header | Global | What it is | In the port |
|---|---|---|---|
| `+0x20` | `0x97a030` | seconds for each space combat, -1 no limit | loaded |
| `+0x24` | `0x97a034` | the combat scheduler's time limit, -1 for none; the Options screen's own setting (`0x455b10`), which the save carries along | the player's own Options setting stays |
| `+0x28` | `0x9c7124` | minutes for each turn | not used, see below |
| `+0x2c` | `0x9c7128` | no turn limit | not used, see below |
| `+0x2d` | `0x9c7100` | difficulty | loaded |
| `+0x30` | `0x97a038` | combats allowed per turn, -1 no limit | loaded |

The original turns the turn limit off itself after loading a game that is not
a network game (`0x4bdbd1`), so the two turn settings never count in a
loaded single-player game, and the port plays an original save only that way.

LOAD GAME lists `SaveGameFiles` and `AutoSaveHistory` (`0x4b0ba0`), not
`LanGame`: a LAN game's saves can be opened only for another network game. The port
opens one alone with `--load SAVE --slot N`, `N` being the person's
empire (1 for the first, which is the default); the other people's empires get
no orders.

**Left out on purpose** (plan 9.34):

* a relation side's war losses this turn (`+0x74` to `+0x8c`): saves hold them (up
  to 4 sides in the long game's), but step 4 of the next turn clears them
  (`0x4ac0a0`, `0x5bebf0`) before anything reads them again;
* the relations' modifier logs (`+0x68`, `+0x160`): only added to
  (`0x5b4b50`, `0x5b1fa0`); no reader was found.

The New Orions' punishment mark (their military's `+0x27c`, the last byte
of `tAIMilitary`) loads into `Empire::smackdown`. It is 0 in all the samples.

## The game state (`0x602950`)

After the version byte: two 2-byte numbers (`+0x8`, then `+0xa`, the
turn: 1 in a turn 1 save), six integers `+0xc` to `+0x20` (the last
three are the game's random seeds), a fixed-point number and three
bytes.

## The small sections (pass 113)

Each reads to its section's last byte in all eight samples.
`moo3_data::gam::small` has the readers, each named after the
original's. In outline:

* **Leaders** (`0x68e5b0`). A letter, then the class's reader (slot
  34): `F` `tLeaderFB`, `L` `tLeaderMain` (five names), `E`
  `tLeaderEntourage`. Any other byte is no leader. Each starts with
  `0x606dc0`: a version byte, a byte, 2 bytes, 4 bytes and a byte.
* **Modifiers** (`0x4181b0`). An 8-byte tag, a fixed-point value, an
  operator byte, then 8 more bytes. Lists of them have a byte count.
* **Species** (`0x6cbbf0`). A 2-byte id before each species, and -1
  after the last one.
  * Each empire has a race record of its own (`0x6cb3a0`), whose first two
    bytes are the empire's `+0x80`. It holds the final modifiers.
  * Two lists of the same length note the picks it was made with
    (`0x6cb5c0`): the pick (`+0x68`) and the option taken (`+0x74`). A pick
    goes by its label for a person's race (`Bioharve`) and by its table for a
    computer's (`RaceBioh`); the special attributes are noted one by one. The
    New Orions' lists are empty.
  * These words are the first eight letters, filled up with zeros after them
    (tags have spaces before them).
  * In 200 saves at hand every computer empire of a race has the same picks
    and modifiers: only a person's race is ever changed.
* **Power ratings** (`tPowerGraph`). One `tPowerGraphEntry` a turn,
  each holding six arrays by empire slot. Then a list of the empires:
  name, slot, race and four numbers.
* **Foreign relations** (`0x5beae0`). One relation for each pair of
  empires, keyed by the two slots in 2 bytes.
  * Each relation holds the messages under way and two stances
    (`0x5d0ca0`), one for each side.
  * A stance has 16 attitudes, a leader and two lists of messages.
  * The writer always writes the leader, and a new relation's reader
    reads it: the reader skips it only when the object has no such
    part, and a new one has one.
  * A message (`0x5b5a10`) is a kind (1 to 33), then the class's
    reader (slot 25), around the base `0x5d6d00`. The base can hold a
    counter-offer of three exchange items (`0x5b92a0`: `ff` for none,
    else a kind, 0 to 5). A gift, a demand and an exchange hold three of the
    sender's and three of the receiver's.
  * An item is its kind and three numbers, its worth to the message's sender
    and receiver and the weight it was drawn by, then: a planet (2) its
    reference (star in the second byte, orbit in the third); a technology (3)
    its tag; a promise (4) the pronouncement's kind; one about a third empire
    (5) that kind and the empire's slot. Money (0) adds nothing.
  * Only messages of turns that are over are in a save. One sent before SAVE
    GAME in the turn being played is not
    ([original-bugs.md](../original-bugs.md), 217).
* **The senate** (`0x608cc0`). The members, then laws and bills. Each
  is a letter for its class (`0x5c4770`), then `0x6086c0` with each
  empire's vote. `M` and `p` have four bytes more.
* **Random events** (`0x6bb230`). Each event lists its effects
  (`0x67ea40`).
  * An effect is an 8-byte class tag, looked up in the table at
    `0x9274d8` (`EvEmpMod`, `EvPltMod`, `EvLdrMod` and so on), then
    the class's reader (slot 2).
  * Each class's reader starts with `tEventSpyEffect` (`0x5f4830`),
    which holds the event's name.
* **No-sync** (`0x4aca00`). Each of the 32 empire slots' notes
  (`0x617e40`), then a byte for each player (`0x4aed60`), then one more
  byte, taken only when it is 0 or 1: the Colonization policy (the
  game's `+0x48`; the writer `0x4ac9a0` puts 1 or 0). It is
  `NoSync::colonization`, and the import turns the policy on for the
  save's people when it is 1 ([`ai.md`](ai.md), "Settling new
  planets").
* **The situation report** (`0x588430`). Each line's kind, its four
  texts and a byte.

## Technology (pass 114)

`0x618380` reads `TECHNOSV`. It reads exactly in all eight samples, and
`moo3_data::gam::technology` holds the reader.

* **Opening:** a version byte.
* **The applications:** a 4-byte count, then that many records
  (`0x617770`, 516 in the samples). Each holds:
  * a name;
  * five tags: its own, its kind, two text tags and a last tag;
  * a list of tags;
  * for each of the 32 empire slots, a list of a tag and a byte;
  * its field's name as a one-byte string;
  * two lists of tag-values;
  * two numbers, the last its id (0 to 515, not in list order).
* **The research:** 32 records, one for each empire slot (`0x618180`).
  Only the slots in play have any entries. Each holds:
  * the six research areas (`0x617c80`);
  * the six fields of study (`0x617d30`): `SocSc`, `BioSc`, `Energ`,
    `MthCm`, `Const` and `Ecnmy`, each with its level and points;
  * the applications researched or under way
    (`tApplicationResearchProgress`, `0x617f90`), each naming its
    application's tag;
  * a list of tags.
* **Closing:** two numbers.

What the research fields mean (pass 120), by where the original keeps
them; they match the port's offsets:

* an application's `+0x1e8` has a bit for each empire slot whose tree
  holds it, and its list for a slot is that slot's own copy of the
  requirements (field tag and level), so the first gives the empire's
  first level;
* an area is a school: lock (`+0x08`), slider (`+0x09`) and points a
  turn (`+0x0c`);
* a field: lock (`+0x08`), level (`+0x10`), highest level a known
  technology needed (`+0x11`), points needed (`+0x14`) and so far
  (`+0x18`), slider (`+0x1c`) and points a turn (`+0x20`);
* a project: its empire's slot (`+0x04`), cost, share, full rate,
  funding, rate, points, overrun points, overruns and overrun roll
  (`+0x08` to `+0x28`), turns (`+0x3c`), discovery flag (`+0x40`), the
  application's tag (`+0x50`) and its state (`+0x58`: 1 shown, 2
  available, 3 known).

Tags keep the first eight characters of an id: `PolyBldMt` is saved as
`PolyBldM`. The Antaran field is never saved: no empire has it.

## The galaxy (pass 115)

`0x403be0` reads `GALAXYSV`. It reads exactly in all eight samples, and
`moo3_data::gam::galaxy` holds the reader. In the turn 10 sample there
are 150 stars, 538 planets, 864 moons and 26 colonies. Its parts:

* **Settings** (`0x5feaa0`). A version byte and 15 numbers. The first
  is the number of stars.
* **Stars.** A count byte. Each star starts with a letter: `S` a star,
  `B` a black hole, `N` a neutron star. Then `0x615460`:
  * its name and position (four fixed-point numbers);
  * its lanes;
  * its colour as red, green and blue;
  * its luminosity and spectral class (`IV`, `F`);
  * then, for `S`, its planets (`tPlanet` slot 356).
* **Lanes** (`0x6dcb80`). A letter: `H` wormhole, `L` warp lane, `O`
  off-road. Then `tStarLane` (`0x615e10`), whose first two numbers are
  the stars at the two ends. A wormhole has a byte more. Any other
  letter is an empty place.
* **Planets.** Each planet is read in this order:
  * its regions (`0x6bc330`);
  * the part it shares with moons (`0x609340`, two picture names
    first);
  * `0x60a730`, which holds:
    * its name and specials;
    * what each empire knows of it (`0x6b2390`): 0 nothing, 3 or 4 a
      scan level, 5 perfect, each with a list for the regions;
    * a flag, then its colony (`0x60a0c0`);
    * the slots in use, each as its number and then the slot, with 255
      at the end;
  * the moons (`tMoon` slot 32).
* **Regions.** Each region holds:
  * its specials and units (`0x5cfe30`);
  * up to three economic activities (`0x669820`). Each is written as
    its slot's number, then a kind: 1 farm, 2 mine, 3 industry, 4
    research, 5 government, 6 military, 7 recreation, or 8. The
    class's reader comes next (slot 39, base `0x5d5eb0`).
  * a byte, 255, to close.
* **Specials** (`0x6c8b70`). A class tag from the table at
  `0x92d680`, then the class's reader (slot 15) around `tSpecialImp`
  (`0x613e60`). The classes are `SpGenerc`, `SpTerfrm`, `SpPrtDep`,
  `SpDeplet`, `SpRuins`, `SpCache`, `SpEvent`, `SpAbnCol`, `SpSplCol`,
  `SpFLUGen`, `SpAntarX` and `SpGuardn`.
* **Population** (`0x6834e0`). `O` is `tOrganicFLU` and `R` is
  `tRoboticFLU`.
* **A last list** (`0x6078b0`). Three entries in the samples.

## The players (pass 116)

`0x6b4150` reads `PLAYERSV`. It reads exactly in all eight samples, and
`moo3_data::gam::players` holds the reader. Each sample has eleven
empires: the New Orions in slot 0, the human player in slot 1, the eight
other races in slots 24 to 31 and a guardian in slot 32. Its parts:

* **The loop.** A slot byte, 255 to end. Then `0x60c970` (a version
  byte, a byte, two bytes, a byte), then the empire (`tEmpire` slot 73,
  `0x677140`).
* **Political units** (`0x60d370`). Empires, sectors, systems and
  planets all start with it: a flag and, if set, the AI part (the
  unit's slot 8 makes it when there is none). Then a reference
  (`0x692190`, three bytes: star and planet for systems), a leader or a
  byte for none, and numbers. An empire's AI is `tAIEmpire` (slot 17,
  `0x5ce280`): `tAICommerce`, a flag, then `tAIMilitary` (`0x5ceb20`).
  The others' AI (`tAISectorAdmiral`, `tAISystem`, `tAIPlanet`) all
  read through `tAICommerce` (`0x5cd8e0`) only.
* **The empire** (`0x5f2250`). In this order:
  * its name, treasury, budget and shares;
  * the leaders (`+0x238`, a list, `+0x24c`, six, three);
  * the foreign offices (`0x5fe210`);
  * the intelligence offices (`0x606390`): seven leaders, the spies
    (`0x614ad0`) and the operations (`0x614f60`);
  * the Antaran expeditions it has out (`0x5cf790`): the task force with
    its ships, phase, finds, whether it has brought an artifact, countdown,
    the star it left and the empire's slot. They are on no sector's list,
    so a ground force's reference to the task force it is aboard (an index
    in the sector's list) never counts them;
  * two population lists;
  * the ground units waiting in its pool (`0x606020`): a name, then
    type, level and experience (`+0x24` to `+0x28`), turns to wait
    (`+0x2a`), wounds (`+0x2c`), three bytes of battle state, species and
    race (`+0x34`, `+0x38`), a flag and the race's `GndCombt` (`+0x40`);
  * the ship designs (`0x5f7130`);
  * the record of its ground equipment (`0x618b20`, `+0x2d4`: armour level,
    armour material, shield, weapon);
  * many figures (`0x60d060`, `0x5fdc10`);
  * a list of byte pairs for each of the 32 empire slots;
  * then its sectors, each a byte and the sector, with 255 at the end.
* **Lists by index.** Many lists are written as a capacity, then the
  index and entry of each one used, until an index of -1 (4 bytes) or
  255 (1 byte).
* **Ship designs.** Each has two lists of components (`0x49f790`). A
  component is a kind tag, which picks the class (`0x5fc120`; the table
  at `0x91de30` is filled by `0x401d30`), then the class's reader (slot
  7). The classes are built on `0x5f7080` and, for most,
  `tShipDesignItemStandard` (`0x5fae60`). A missile rack holds a
  chassis, and a chassis holds a warhead or fighter weapon.
* **Sectors** (`tSector` slot 73, `0x6c2e60`, with no version byte of
  its own; then `0x6108c0`). Its political unit, two leaders, its ships
  (`0x5fd730`) and task forces (`0x605c40`). Then its systems: an index
  byte, the star's index in the galaxy, then the system, with 255 at
  the end.
* **Ships** (`0x5fd730`). Each has a position (`0x401fe0`): `S` at a
  star, `W` on a lane, `D` in deep space or `U` on a lane not yet
  found. Then a name and a group (`0x5fd5d0`), which holds three lists
  of slots (`0x610c10`, as on planets).
* **Systems** (`tSystemImp` slot 73, `0x6da1a0`, then `0x6163b0`). Its
  political unit, references, units (`0x5cfe30`), slots and figures,
  then each planet: its orbit and its political unit (`tPlanet` slot
  73 is `0x60d370` itself).

## What the galaxy's fields mean (pass 117)

The port builds its map from the galaxy section (`moo3_sim::original`).
These are the fields it reads, by where the original keeps them:

* **Stars.** The position is x, y, height and the distance from the
  centre in the plane, in parsecs. `+0x54` is the number of planets and
  `+0x55` the first orbit. Then the temperature (`+0x80`), luminosity
  (`+0x88`), mass (`+0x90`), radius (`+0x98`) and age (`+0xa0`). The
  spectral class is kept without its subclass (`F`, not `F2`).
* **Lanes.** Each lane is listed under one of its two stars. The 8-byte
  number at `+0x18` is its length in parsecs (the distance between its
  stars, height included). A wormhole's byte is the
  wormhole's length roll (4 to 8 in the samples).
* **Bodies** (`0x609340`, at planet `+0x60`). `+0x0c` is 0 for a planet
  and the planet's orbit for a moon; `+0x0d` is a planet's orbit and a
  moon's slot. Then the year (`+0x10`), the temperature index and
  atmosphere (`+0x19`, `+0x1a`), the terraformed climate (`+0x20`,
  `+0x28`, equal to the planet's own when it is not terraformed),
  minerals, gravity and biodiversity (`+0x30`, `+0x34`, `+0x38`) and the
  picture (`+0x3c`). The size is the number of regions.
* **Regions** (`0x6104b0`). `+0x08` is the slot of the empire the
  region answers to (255 for none: natives on a planet nobody owns have
  none) and `+0x10` the number of people. `+0x18` and `+0x19` are their
  species and race (255 with nobody): natives are species 8 to 18, race
  0, and an empire's own people carry its race's two numbers. `+0x1c`
  and `+0x20` are the unrest state and score, `+0x28` the terrain (0 to
  2) and `+0x2c` the ecosystem (-2 to 2, as a 4-byte number; `+0x30`
  holds the same). `+0x40` is its infrastructure and `+0x48` the
  planet's idle share (planet `+0x48`, the same in every region; 7.4,
  2026-12-17: the port's own idle share after a turn equals the next
  save's to the last bit). The units at `+0x5c` are its buildings, by
  tag.
* **A colony** (`0x60a0c0`) is kept for every planet with people,
  natives' planets included (their ledger is all 0). The first of the
  five figures at `+0x1d8` is the turn's growth summed over the
  regions.
* **Moons** keep each region's terrain and ecosystem only
  (`0x607760`).
* **A system's planets** in the players section are named by orbit.

## What an empire's fields mean (pass 118)

The port reads these from the empire record (`0x5f2250`), by where the
original keeps them; the offsets match what the port already knew:

* `+0x84` the capital, as a reference (`0x692190`): the star in the
  second byte, the orbit in the third;
* `+0x8c` bankrupt, `+0x90` the government, `+0x94` the turns since it
  changed, `+0x98` whether that moved to another series;
* `+0x9c` the treasury, `+0xa0`, `+0xa8` and `+0xb0` the empire's,
  systems' and planets' tax rates;
* `+0xb8` the ten budget items' costs and `+0xe0` their shares in
  thousandths (the port has the first four);
* `+0x110` research points, `+0x14c` the war footing, `+0x150` the
  spending policy, `+0x200` and `+0x204` oppression and slave
  oppression.

The player record before it (`0x60c970`) holds the colour (`+0x1a`) and
flag (`+0x1c`). The header's race tag `RACE7002` is species 7, race 2.
`MASTERSV` lists the 50 Master's notes by number (their rows in
`MastersNotes.txt`, from 1), each with a flag for a note the player has
seen (`masters-notes.md`). An earlier reading took the numbers for
player slots; in the samples the flags are notes 1 (`GMap1`) and 24 to 31
(the finance and empire screens' notes).

## Where the ships are (pass 119)

A ship is a slot (`0x5fd510`): its owner's slot, its design's index and
four bytes (the third and fourth look like a race and a species number;
not used). Ships are held in three lists: a system's ships (system and
orbital ships) in the system record, the empire's free star ships at
empire `+0x2a0`, and task forces. The save does not say where a free
ship is; the port puts them at the capital.

The sector's first list is its task forces (`tFlotilla`, `0x5fd730`):

* `+0x09` disband at the end of the turn; `+0x0c` the position; `+0x14`
  the rest of the route;
* `+0x1c` the owner as a bit, `+0x20` the order kind (0 none, 1 settle,
  2 to 5 the AI's duties, -1 for a person's), `+0x24` its star, orbit,
  moon flag and empire;
* `+0x2a` the star it last left (65535 before it has moved), and
  `+0x2c` set while it is blocked after getting away from a battle (0
  in every sample);
* `+0x48` its job (`0x5fd5d0`): three rings of slots (core, escorts,
  pickets), the name, the mission (`+0x60`, a row of `MissionShips`),
  size (`+0x64`) and finished flag (`+0x75`).

On a lane the position holds the lane's two ends, the star it is
heading for and how far it has gone of the lane's cost (10 per parsec):
a scout at warp 85 is 85 along a 196 lane after its first turn. The
samples settle which star is which: a task force on its last leg is
going to its order's star, which is the position's star, and `+0x2a` is
the lane's other end; one that has arrived keeps the star it came from
in `+0x2a`. (Until pass 162 the port read the two the other way round
and loaded task forces flying backwards.) The sector's second list (`0x605c40`) is
empty in every sample.

A design record is a `.shp` file's layout exactly, so the install's
design reader reads it.

## An empire's main figures

`0x60d370` reads, after its version byte and the modifier part: a
colour, an object reference, a fixed-point number, five integers at
`+0x30` to `+0x40` (taxes, gross product, ...) and another fixed-point
number. `0x5f2250` then reads the empire's name and, among much else:
two bytes, the colour, `+0x88`, a byte, `+0x90`, `+0x94`, a byte, the
treasury (`+0x9c`), three fixed-point numbers, the ten budget items'
costs (`+0xb8`), the ten budget shares in thousandths (`+0xe0`),
`+0x108` to `+0x14c`, and the general budgetary policy (`+0x150`).

The port first found each empire by its name from the header and read
these figures around it. It now reads the players' section record by
record (`moo3_data::gam::players`), the intelligence offices' spies,
training lines and risks included (`moo3_sim::original::spies`, #361);
see [`../design/save-import.md`](../design/save-import.md) for what each
part fills.

## What the samples show

The three samples (turns 1, 5 and 10 of the Human game in
[`../parity/observed-original.md`](../parity/observed-original.md)):

* At turn 1 every empire's budget shares are the starting ones (100, 50,
  50, 0) and every item costs 0, though the game's budget tab showed the
  adviser's 77, 33 and 14 AU. So a save holds the state before the
  turn's orders: the person's adviser's orders (and a computer's, made in
  turn step 2) are carried out with the turn.
* The Human empire's shares are 254, 109 and 47 at turns 5 and 10, the
  ones that give 77, 33 and 14 AU of turn 1's 305 AU. So after turn 1 the
  adviser leaves a person's shares alone, as found in pass 111. Each
  computer empire's shares change from turn to turn.
* The Human empire at turn 1: taxes 140, gross product 1337, treasury
  165, the figures the game showed.
