# Map of the original Master of Orion 3 install

Survey of the GOG release (v1.25, GOG game id 1207658858) as installed at
`C:\GOG Games\Master of Orion 3`. Done read-only on 2026-12-10. No game file
is, or may ever be, committed to this repository: the rewrite must load assets
from the player's own install at runtime.

## TL;DR

* The whole game is one 7 MB 32-bit executable (`moo3.exe`) plus Bink video.
  Every `.mob` file is a **plain, uncompressed ZIP archive**, so all data is
  readable with any ZIP library.
* Game rules live in **86 tab-separated text "spreadsheets"** (techs, races,
  combat, diplomacy, AI, economy). This is the single most valuable find:
  most balance numbers can be read, not reverse-engineered from code.
* **Multiplayer code is still in the GOG exe.** It uses plain Winsock TCP/UDP
  (not DirectPlay), a host/client lockstep of per-turn *player command
  buffers*, LAN discovery, direct IP, and GameSpy matchmaking
  (`master.gamespy.com`, host port **25711**). GameSpy was shut down in 2014,
  which explains why matchmaking no longer works; LAN/direct IP may or may not
  still work and is worth testing on two PCs.

## Top-level files

| File | What it is |
|---|---|
| `moo3.exe` (7.3 MB) | The game. PE32 i386 GUI. Linker version 2.50 and Mac-style `:Folder:` paths suggest a Metrowerks CodeWarrior build sharing code with the Mac port. Unusual sections `.cms_t`/`.cms_d` (~0.5 MB each) and a second `.idata`: likely a protection/patch layer, unidentified. Built on Quicksilver's in-house engine (`Q5_Init`, `RT_Init`, `MainSequence`, `SOFTWARE\Quicksilver\Debug`). |
| `binkw32.dll` | RAD Bink video player (only 9 imports used). |
| `__redist/ISI/scriptinterpreter.exe` | GOG installer helper, not game code. |
| `Manual.pdf` (8.5 MB) | Original manual: rules reference for gameplay behaviour. |
| `readme.txt`, `patch_readme.txt` | Release notes for v1.2.5 patch; includes multiplayer fixes (see below). |
| `goggame-*`, `goglog.ini`, `unins000.*`, `webcache.zip`, `*.ico`, `.lnk` | GOG wrapper/installer files. Installer writes `HKCU/HKLM\Software\Infogrames\Master of Orion III` (`Program Location`, `Version`=1.25). |
| `EULA.txt` | Licence. |

### What the exe imports

| DLL | Use |
|---|---|
| `ddraw.dll` (DirectDrawCreate) | 2D rendering. Strings also mention a D3D manager (`tD3DMgr`). |
| `dsound.dll` | Sound. |
| `wsock32.dll` | **Networking**: `socket bind listen accept connect send recv sendto recvfrom select gethostbyname inet_addr setsockopt`. TCP for game traffic, UDP for LAN discovery/GameSpy queries. |
| `winmm.dll` | `timeSetEvent` timers. |
| `kernel32` | Threads, semaphores, critical sections, `GetPrivateProfile*` (INI files). |
| `advapi32` | Registry reads only. |
| `user32`, `gdi32` | Window, input, fonts. |

No DirectPlay, no lobby DLLs, no third-party net library besides GameSpy's
`gserverlist.c` code statically linked in.

## Data sets: `GameDataSets/Classic_01/`

The game supports multiple data sets (folder name is stored in save headers).
Inside, `GameData` = rules/text, `GameAssets` = media. `Common` is
language-neutral, `English` is localised.

### `.mob` archives (all plain ZIP, "stored", no compression)

| Archive | Size | Contents |
|---|---|---|
| `GameData/Common/Spreadsheets.mob` | 0.8 MB | 86 tab-separated `.txt` rule tables (list below). |
| `GameData/Common/DataTags.mob` | 2.4 MB | 43 `.dat` UI layout files, one per screen (`MultiPlayerScreen`, `ShipDesign`, `SpaceCombat`, ...). Binary, big-endian, tag-based with byte-reversed FourCCs (`TCERNIUE` = `EUINRECT`, `reffuB` = `Buffer`). Read by `moo3_data::layout`; see [`ui-layouts.md`](ui-layouts.md). |
| `GameData/Common/Ships.mob` | 33 KB | 19 `.shp` prebuilt ship designs (`General/` starter ships, `New Orions/`). Binary, big-endian, UTF-16 names, reversed FourCC tags. |
| `GameData/Common/MiscText.mob` | 0.2 MB | Credits and leader names (UTF-16LE). |
| `GameData/English/wStrings.mob` | 2.6 MB | 64 UTF-16LE string tables, one per screen, `\*KEY text` lines. Includes encyclopedia and help text. |
| `GameAssets/Common/Graphics.mob` | 90 MB | 2,789 entries, 1,858 of them PNG pictures (UI, planets, flags, space combat frames), plus 5 `.ifl` animation lists and one `.vsx`. Read by `moo3-client`. |
| `GameAssets/Common/Objects.mob` | 44 MB | 27 `.vsx` 3D models (strings mention pos/colour/normal "packing modes"). Not decoded yet. |
| `GameAssets/Common/Movies.mob` | 70 MB | 150 entries, Bink (`.bik`) video, mostly diplomacy portraits. |
| `GameAssets/Common/Sound.mob` | 35 MB | 251 AIFF sound effects (uncompressed PCM). Read by `moo3_data::assets::Aiff`. |
| `GameAssets/English/EnglishSound.mob` | 48 MB | 221 AIFF voice files. |
| `GameAssets/Common/Fonts.mob` | 0.1 MB | Eurostile TTF/OTF + `fonts.txt`. |

### Loose files

* `GameAssets/Common/FSMovies/*.bik`: 13 full-screen Bink movies (intro, victory/defeat, senate, logos); see [`movies.md`](movies.md).
* `GameAssets/Common/Cursors/*.cur, *.ani`: 19 Windows cursors.
* `GameData/Common/Music/<RaceGroup>/*.aif`: 49 AIFF tracks in all, a folder per race family plus `UI` and `Credits`
  (Buildup / Conflict / Defeat / Diplomatic / Victory); `musicInfo.txt` maps
  the two-digit suffix to races (00 Human ... 72 Grendarl). Read by `moo3_data::music`.

### Spreadsheet format

Text, CRLF, tab-separated, many tables per file:

```
TableStart\t<TableName>
ColumnHeadingsStart\t<col>\t<col>...
RowHeadingsStart ...
<rows>
```

Rows are keyed by 8-character `Type_ID`s; the exe reports "Duplicate ...
Type_ID %8.8s (row %d) in table %s", so the loader is strict. One table per
concept, so a Rust loader can be generic (table name -> rows -> typed columns).

The 86 files: AIPlanet, AITables, AdvanceAfterCombat, Antaran, BaseRelations,
BattlePlan, CheatCodes, CollateralDamage, DEATables, DevelopmentPlans, Diplo*
(10 files), Disinformation, Effects, ForcedLabor, ForeignRelations,
GCArmySize, GalaxyConfigurations, GovernModifiers, GroundCombat,
HomeWorldDefault, Intelligence*, InterestRateAdjust, LeaderBonus,
LeaderPersonality, MOO3_Starsheet_EXP, MastersNotes, MilitaryAI, MissileInfo,
Modifiers, MoleNames, Moo3Sounds, Music, OrionSenate, PlanetImages,
PlanetLabels, PlayerColors, Population, PowerGraph, RadioShowTags,
RandomEvents, Research, Restrictions, Roadblocks, SCD_Effects, SciRep* (6),
Sitrep, SitrepFilters, SpaceCombat, Specials, Spy* (8), StarLane, StarNames,
StartShips, StmtInput, SystemEvalModifiers, TaskForceRules, TechTables,
UnitValues, WeaponsTable, bonustables, fighterweapons, gcRaceModifiers,
habitability, racemodifiers, shipVisualInfo, terrainmaps, unrest.

### Config, saves, debug switches

* INI files: `Moo3Prefs.ini`, `Moo3Settings.ini` (not present until the game
  runs), plus `QSDEBUG.INI` for the engine debugger.
* Saves: `SaveGameFiles\*.gam`, autosaves `SaveGameFiles\AutoSaveHistory\AutoSave_%05d.gam`.
  zlib is linked in; patch 1.2.5 says save games and command buffers are
  compressed for network transfer.
* Developer preference keys found in the exe, useful later for test parity:
  `startWithThisGameState`, `TurnsPerTurn`, `AutoHitDone`,
  `LocalComputerPlayerAI`, `enableSpaceCombat`, `enableGroundCombat`,
  `disableFogOfWar`, `skipVersionCheck`, `debugMsgNetwork`,
  `debugMsgRandNums` (RNG tracing: a sign they hunted desyncs), and others.
  They are read by `0x41bec0` into the preferences object at `0x97a028`
  (plan 9.53). `enableSpaceCombat` (`+0xdb`) and `enableGroundCombat`
  (`+0xdc`) skip those turn steps when 0; `disableFogOfWar` (`+0xf4`) stops
  ship detection inside a space battle and nothing else; `disableMilitaryAI`
  (`+0xe6`) stops the computer's military and `disableMilitaryMaint` (`+0xe5`)
  military upkeep. `AutoHitDone` (`0x9d8bf0`) and `TurnsPerTurn`
  (`0x9e3604`) make turns end by themselves (`0x4d0440`), without giving the
  empire to the computer.

## Multiplayer: how the original worked

Evidence from the exe, string tables and patch notes.

**Transport.** Winsock TCP/IP, up to **8 players**, "LAN or Internet"
(readme; the code takes 16, [`ui-layouts.md`](ui-layouts.md), "How many people"). Three connection modes in the menu (`wsMultiPlayerScreen`):
*LAN* (host or join a LAN game, UDP discovery: "Could Not Find Any LAN
Servers!"), *IP Address* (join a given address), *GameSpy* (matchmaking).
Command-line flags `-host`, `-connect`, `-name`, `-gamename` exist.

**Matchmaking.** GameSpy master server `master.gamespy.com`, game name
`moo3`, heartbeat strings advertise `hostport 25711`, `maxplayers 8`, states
`openwaiting` / `closedplaying` / `exiting`. GameSpy shut down in 2014, so this
path is dead in every copy. That is the most likely reason multiplayer is
called "disabled" today; whether LAN/direct IP still work needs a two-PC test.

**Topology.** Client/server with the host as a player. "The host must always
be one of the players"; if the host's empire is eliminated the game ends
("Host Disconnected") and another player must re-host by resuming the save.

**Turn model.** Simultaneous turns, lockstep on commands. The wait screen
phases (`GWTITLE1-7`) show the sequence:

1. Choosing Empires
2. Receiving Command Keys
3. Empire Turn Commands
4. Space Combat
5. Space Bombardment
6. Ground Combat
7. Aging Galaxy (turn processing, `tGameStateProcessGameTurn`)

Classes `tPlayerCommandBuffer`, `tEncryptedPlayerCommandBuffer` and
`tPlayerCommandBufferEncryptionKey` show each player's turn orders were
packaged as an encrypted command buffer; keys were exchanged first,
presumably so nobody could read others' orders before committing. Other net
messages: `tChatMessage` (to all / allies / enemies / one empire),
`tConnectionPing`, `tQueryPing`, `tConnectionReport`, `tStartUpInfo`.

**Determinism.** Patch notes fix "multi-player synchronization problems"
(Orion smackdown logic), so every machine ran the simulation itself from the
same commands, i.e. deterministic lockstep, and desyncs were a real bug class.

**Combat.** Real-time space combat is shared: players can watch or cede
battles to allies (`tCombatSchedulerActions`); many 1.2.5 hang fixes were
here (clients stuck after combat, bombardment after ceding removed).
`tSpaceCombatDisconnectEvent` and string `MLTPLRDC` "has disconnected. Empire
is reverting to AI control" show dropped players were handed to the AI.

**Resume.** Multiplayer games resume from a save; the host copies the save
to clients that lack it (`tGameStateFileCopy`, "Copy Save Game",
lobby entries coloured blue when a copy will happen).

### What this means for the rewrite

* Our deterministic headless sim matches the original's design. Keep it:
  lockstep on per-turn command buffers, with a state hash per turn to catch
  desyncs early (the original evidently lacked one).
* Replace GameSpy with direct IP + LAN discovery first, and a small
  self-hostable relay/lobby later (NAT traversal is the hard part today).
* Real-time combat needs its own lockstep tick protocol or a host-authoritative
  mode; it caused most of the original's multiplayer hangs, so design it
  early.
* Keep "drop to AI" and "re-host from save" as first-class features.

## Recommended reverse-engineering order

1. **Archive reader** (`.mob` = ZIP). Small Rust tool that lists and reads
   files straight from the player's install path. Unblocks everything.
2. **Spreadsheets** -> typed Rust data. Start with GalaxyConfigurations,
   StarLane, StarNames, HomeWorldDefault, habitability, racemodifiers,
   Population, TechTables/Research. These feed the existing galaxy sim.
3. **String tables** (`wStrings`, UTF-16) for names, tech and encyclopedia
   text the sim and UI reference by key.
4. **Ship designs** (`.shp`) and WeaponsTable/SpaceCombat/MissileInfo, to
   model task forces and combat.
5. **Manual + spreadsheets vs behaviour**: write sim rules from the manual,
   use the exe (Ghidra) only where formulas are not in the data (turn
   processing order, combat resolution, AI).
6. **Network protocol capture** on two PCs over LAN, if it still connects:
   Wireshark on TCP 25711 to see handshake and command buffer flow. Reference
   only; we will design our own protocol.
7. **Save format** (`.gam`, zlib) only if importing old saves is wanted.
8. **Assets last** (Graphics/Objects/Sound/Movies `.mob`, `DataTags` UI
   layouts), once the graphics library is chosen. Bink video can be played
   with existing open decoders or skipped.

## Not yet done

* Listing contents of the five large asset archives.
* Testing whether LAN/direct IP multiplayer still works in the GOG build.
* Identifying the `.cms_t`/`.cms_d` exe sections.
