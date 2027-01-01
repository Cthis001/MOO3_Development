# moo3.exe: first reverse-engineering pass

Notes from a first look at the GOG v1.25 `moo3.exe` (7,268,864 bytes), done
2026-12-10 with the scripts in `tools/re/` (pefile + capstone, no Ghidra yet).
Addresses are virtual addresses with the default image base `0x00400000`.
These notes describe behaviour in our own words; no decompiled code is kept in
this repo.

## TL;DR

* There is **one binary to study**: `moo3.exe`. `binkw32.dll` is stock RAD Bink
  and the rest of the folder is GOG wrapper files. No game DLLs.
* The `.cms_t` / `.cms_d` sections are almost certainly **SecuROM copy-protection leftovers** (SecuROM 4.x used these section names),
  not game code. The entry point sits in `.text`, so GOG's build skips them.
  Ghidra analysis can ignore both sections.
* The exe keeps a **name for every major C++ class** (587 `t*` names, e.g.
  `tGameStateProcessGameTurn`, `tEncryptedPlayerCommandBuffer`). They give us
  the original architecture for free and will anchor Ghidra's vtable/class
  recovery.
* The game's random numbers come from a **Wichmann-Hill generator** (three
  15-bit LCGs, seeds `startingSeedX/Y/Z` in prefs). It has an
  **integer-only range function**, which is how the original kept multiplayer
  in sync across PCs. Details below: this matters for our deterministic sim.
* The **network layer** is a small Winsock wrapper at `0x76a060`-`0x76bc00`:
  TCP host/client on port **25711** with an 8 MB send buffer, plus a UDP
  broadcast socket for LAN discovery. GameSpy code sits separately at
  `0x769a10`-`0x76a060` and `0x7c5fc0`-`0x7c83xx`.

## Toolchain and layout

* Compiler: **Metrowerks CodeWarrior** for Win32 (linker 2.50, "MW Win32
  Runtime" string, CodeWarrior C++ exception tables in `.exc`, `std::` from
  MSL). Calling convention is mostly `thiscall` with `ecx` = `this`, frames via
  `push ebp; mov ebp, esp`. PE timestamp is zeroed.
* Engine: Quicksilver's in-house "Q5" (`Q5_Init`, `RT_Init`, `MainSequence`,
  `ClientMain`), with a kernel thread map and a runtime-transition detector.
* Statically linked third-party code (no need to study): zlib, libpng 1.0.6,
  FreeType (`ftobjs.c`, `ftstream.c`, TT/CFF loaders), GameSpy
  `gserverlist.c`, RAD Bink imports.

| Section | VA | Size | Notes |
|---|---|---|---|
| `.text` | `0x401000` | 4.0 MB | All game code. Entry point `0x7d3490` (CodeWarrior startup). |
| `.rdata` | `0x7fc000` | 0.8 MB | Constants, strings, class names. |
| `.exc` | `0x8d0000` | 126 KB | CodeWarrior C++ exception-range tables. Useful for function bounds. |
| `.data` / `.bss` | `0x8f1000` / `0x957000` | 0.4 / 0.6 MB | Globals, including the prefs key-name table. |
| `.idata` | `0x954000` | 4.7 KB | Real import table (9 DLLs, list in `original-install-map.md`). |
| `.cms_t` / `.cms_d` | `0x9ec000` / `0xa72000` | 0.5 MB each | SecuROM (high entropy 7.77, own `VERSION.dll` import, `SCSecureConnect`, COM `CmdLineExt` registration strings). Dead in the GOG build. |
| second `.idata` | `0xaf6000` | 6.7 KB | Belongs to the SecuROM layer, not referenced by the PE header. |

## Class names: the original architecture

The full list is easy to regenerate (`strs.py` then grep `^t[A-Z]`). The
groups that matter most for the rewrite:

* **Game flow is a state machine**: `tGameStateBase` with ~40 states
  (`TitleScreen`, `MakeGame`, `NewMulti`, `MultiPlayerScreen`, `Waiting`,
  `GenericWait`, `PlayingGame`, `ProcessGameTurn`, `SpaceCombat`,
  `FileCopy`, `EndGame`, plus many `*Test` states for developer tools).
* **Simulation objects**: `tEmpire`, `tPlayer`, `tSystem`, `tStar`,
  `tPlanet`, `tMoon`, `tRegion`, `tSector`, `tFleet`, `tFlotilla`,
  `tGroundForce`, `tShipInstance`, `tLeader`, `tStarLane`/`tWarpLane`,
  `tWormHole`, `tBlackHole`. Each main object has an `*API` twin
  (`tPlanetAPI`, `tEmpireAPI`, ...) and per-player scan views
  (`tPlanetScanNoData`, `...Lvl3Data`, `...Lvl4Data`, `...PerfectData`):
  **fog of war was modelled as per-empire snapshots at different detail
  levels**, not a visibility flag. Worth copying as a design.
* **Economy**: one `*DEA` class per planetary development area (`tFarmDEA`,
  `tMineDEA`, `tIndustryDEA`, `tResearchDEA`, `tGovDEA`, `tMilitaryDEA`,
  `tRecDEA`), matching the DEA rows in the spreadsheets.
* **Effects/modifiers**: `t*ModifiersEffect` for empire, planet, system,
  sector, political unit and leader, plus `tUnitEffect`, `tResearchEffect`.
  Modifiers are applied by scope, which the spreadsheet `Modifiers` table
  should map onto.
* **AI is split by ministry**: `tAIEmpire` owns `tAIBudget`, `tAICommerce`,
  `tAIForeignOffice`, `tAIMilitary`, `tAIPersonnel`, `tAIResearch`,
  `tAISecurity`, `tAISocietalRelations`, `tAIStatisticsBureau`,
  `tAITerritorialAdministration`, `tAISectorAdmiral`, `tAIPlanet`. AI
  decisions are issued as `tAICommand*` objects (one to five args, or a
  buffer), i.e. **the AI produces the same kind of commands a human does**.
* **Diplomacy**: ~40 message classes (`tPeaceOfferMessage`,
  `tDeclareWarMessage`, `tTradeAgreementMessage`, `tQuidProQuoMessage`,
  `tThreatMessage`, ...) plus exchange items (money, planet, technology,
  pronouncement). Orion Senate: `tOrionSenateBill`, `tOrionLaw`,
  `tSenatePresident`, vote statuses.
* **Space combat** is three layers: `tSCAI_*` (tactical AI: intercept,
  group attack/retreat, waypoint and orbital movement), `tSCD_*` (combat
  "director" events: weapons fire, shield hits, ship death, warp out,
  formation and fighter/missile manoeuvring) and `tQuery_*` (rules queries:
  `ReadyToFire`, `FireWeapons`, `RangeModifiers`, `ApplyDamage`,
  `DamageDistributionOrder`, `BombardmentStrength`). The `tQuery_*` set is
  the combat rules API and the first place to look for formulas missing from
  `SpaceCombat.txt`/`WeaponsTable.txt`.
* **Network/turn**: `tPlayerCommandBuffer`,
  `tEncryptedPlayerCommandBuffer`, `tPlayerCommandBufferEncryptionKey`,
  `tStartUpInfo`, `tConnectionPing`, `tQueryPing`, `tConnectionReport`,
  `tChatMessage`, `tCombatSchedulerActions`,
  `tGroundCombatSchedulerActions`, `tCombatResultsForPlayer`,
  `tSpaceCombatDisconnectEvent`, `tGameStateFileCopy`.

## Random numbers (determinism)

Found by searching for the Wichmann-Hill moduli 30269, 30307, 30323.
Class `tWHRandomNumberGenerator`; the state is three 32-bit seeds at
`this+4/+8/+0xc` plus a **call counter** at `this+0x1c` that increments on
every draw (the `debugMsgRandNums` pref presumably logs it to hunt desyncs).

* `0x6f6610` **next float**: steps the three generators
  (`s1 = 171*s1 mod 30269`, `s2 = 172*s2 mod 30307`, `s3 = 170*s3 mod 30323`)
  and returns the fractional part of `s1/30269 + s2/30307 + s3/30323` as a
  `double`. This is the textbook 1982 algorithm.
* `0x6f66e0` **range via float**: `lo + trunc(r * (hi - lo))`, with an
  optional step size. Uses x87 floating point.
* `0x6f67b0` **range, integer only**: steps the generators, then computes
  `(s1*n/30269 + s2*n/30307 + s3*n/30323) mod n + lo` with 64-bit integer
  maths (`n = hi - lo`). No floating point at all.

What this means for us: the original shipped a float path and an
integer-only path; the integer one is the safe choice across CPUs/compilers.
Our Rust sim should use a single integer-only RNG per game (we can pick a
better generator than Wichmann-Hill; we are not bound to its output), log a
draw counter per turn, and include RNG state in the per-turn state hash.
If we ever want bit-identical replays of original games we would need this
exact generator, but that is not a goal.

## Network layer

Functions calling `wsock32` (from `xref_imports.py`):

| Address | Role (inferred) |
|---|---|
| `0x76a060` | Create UDP socket, resolve host name, bind. |
| `0x76aa00` | Net manager constructor: sets **port 25711** for both the game and discovery fields, 100,000 as a `double` (`+0x11b0`: how long a LAN search waits, in microseconds, used only by `0x76b430`; no limit on a silent player), clears state. Object is > 4.5 KB (connection table inside). |
| `0x76aaa0` | UDP socket with `SO_BROADCAST`: **LAN discovery**. |
| `0x76ac10` | Main network pump (~3 KB): `select` over sockets, `accept` new clients, `recv` TCP, `recvfrom`/`sendto` UDP. Loops check against 64 (`0x40`), likely a socket/connection cap. |
| `0x76b390`, `0x76b430` | TCP send; UDP discovery reply/query. |
| `0x76b730` | Parse a dotted IP (`inet_addr`): the "IP Address" join path. |
| `0x76b760` | **TCP connect** (client), sets `SO_SNDBUF` to 8 MB. |
| `0x76b960` | **TCP listen** (host), backlog 5. |
| `0x769a10`-`0x769b70`, `0x7c5fc0`-`0x7c81e0` | GameSpy heartbeat to `master.gamespy.com` and server-list client. Dead service. |

Observations:

* `TCP_NODELAY` is never set, so Nagle was on. Fine for turn-based traffic,
  bad for real-time combat sync; our protocol should disable it (or use UDP
  with our own reliability) for combat.
* The 8 MB send buffer fits the design of shipping whole compressed save
  games to clients (`tGameStateFileCopy`).
* Host = server = player, as already noted in `original-install-map.md`.

## Next steps (Ghidra pass)

Needs Ghidra plus a Java 21 runtime installed outside the repo (pending
cthis's OK). Then, in this order:

1. Import `moo3.exe`, mark `.cms_t`/`.cms_d` as non-code, run auto-analysis
   headless, and use the class-name strings to label vtables.
2. **Turn processing**: decompile `tGameStateProcessGameTurn` and list the
   order of sub-steps (production, research, population growth, movement,
   combat scheduling, events, senate). This is the rule most absent from the
   data tables.
3. **Command buffer format**: find what `tPlayerCommandBuffer` serialises and
   how `tEncryptedPlayerCommandBuffer` encrypts it, and the message framing
   used by the network pump at `0x76ac10`.
4. Combat rules via the `tQuery_*` classes.
5. Where the spreadsheets' columns are read (`Duplicate ... Type_ID` loader),
   to tie each column to the code that uses it.
