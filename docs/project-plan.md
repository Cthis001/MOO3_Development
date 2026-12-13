# MOO3 rewrite: project plan and work breakdown

Last updated: 2026-12-10. Update the status columns in the same PR that
finishes a deliverable.

## 1. Goal

Rewrite Master of Orion 3 from the ground up in Rust, so it runs reliably on
modern hardware. The original (GOG v1.25) is known to crash mid-game, most
likely from memory errors. The rewrite plays the same game, read from the
player's own install, without that class of bug.

### Success criteria

1. A full single-player game, start to victory, runs without crashing.
2. **Multiplayer works** (hard requirement): up to 8 players over LAN and
   direct IP, simultaneous turns, resume from save, dropped players handed to
   the AI, and no "game over for everyone" when the host is eliminated.
3. Rules match the shipped game data, with known errata decided and written
   down (see [`rules/manual-vs-game.md`](rules/manual-vs-game.md)).
4. Builds and passes CI on Windows, macOS and Linux.

### Constraints and decisions

| Topic | Decision | Recorded |
|---|---|---|
| Language | Rust, stable toolchain | 2026-12-09 |
| Memory safety | `unsafe` forbidden workspace-wide | PR #1 |
| Determinism | Sim is deterministic from a seed (`GameRng`, no OS RNG or clock). Needed for lockstep multiplayer and replayable bugs | PR #1 |
| Original files | Never in the repo. Read at runtime from the player's install via `MOO3_INSTALL_DIR` | PR #2, #4 |
| Graphics library | **wgpu + winit** (see [decision doc](decisions/graphics-library.md)). Added only in the client crate when phase 6 starts. Core and sim may never depend on one | 2026-12-12 |
| Licence | Private project, no licence | 2026-12-10 |
| Merging | PRs merge as soon as CI is green | 2026-12-10 |

## 2. Approach

* **Data first.** Most balance numbers live in 86 tab-separated rule tables
  inside `Spreadsheets.mob`. Load them, don't reverse-engineer them.
* **Manual plus data for rules, disassembly only for gaps.** Ghidra is used
  where formulas aren't in the data: turn order, command buffers, combat
  resolution, AI.
* **Headless sim before any graphics.** The sim is a library that takes
  orders and exposes state. A CLI runner (`moo3-headless`) drives it for tests
  and 10,000-turn soak runs in CI.
* **Multiplayer designed in from the start.** Lockstep on per-turn command
  buffers like the original, plus a per-turn state hash to catch desyncs.
  The AI issues the same commands a human does.

## 3. Phases and milestones

| Phase | Milestone | Exit criteria | Status |
|---|---|---|---|
| 0. Foundations | M0: workspace and CI | Crates, lints, 3-OS CI, soak run | **Done** (PR #1) |
| 1. Understand the original | M1: original mapped | Install map, rules spec, data loader, exe first pass, Ghidra passes on turn order, command buffers, orders, espionage, aging, combat damage, column usage, economy formulas, government/unrest/research, string tables, ship designs; still open: 2.12, 2.13 | **In progress** |
| 2. Core simulation | M2: a galaxy that lives | Galaxy, planets, population, economy, research and ship movement run for 1,000 turns headless from real data, deterministically | **In progress**: turn pipeline, commands, galaxy generation, star systems and homeworlds done |
| 3. Conflict and politics | M3: full rules, AI vs AI | Space and ground combat, diplomacy, Senate, spies, events, victory; AI empires play a full game to the end headless | Not started |
| 4. Multiplayer | M4: two PCs play a game | Command protocol, LAN discovery, direct IP, resume, drop-to-AI, desync detection, shared combat | Not started (design inputs from phase 1) |
| 5. Frontend | M5: playable by a human | Graphics library chosen, client crate, assets loaded from the install, all main screens | Not started |
| 6. Polish and release | M6: 1.0 | Save/load, settings, performance, long-game soak, parity tests against the original | Not started |

Phases 2 and 4 overlap on purpose: the command and turn-pipeline design
(4.1, 4.2) must be fixed before the sim grows too large to change.

## 4. Work breakdown structure

Status: **Done**, **In progress**, Not started. PR numbers link the work.

### 1. Foundations

| ID | Deliverable | Status |
|---|---|---|
| 1.1 | Cargo workspace: `moo3-core`, `moo3-sim`, `moo3-headless` | **Done** (#1) |
| 1.2 | Deterministic RNG, typed ids, math helpers in `moo3-core` | **Done** (#1) |
| 1.3 | CI: fmt, Clippy, build and test on Windows/macOS/Linux, 10,000-turn soak | **Done** (#1) |
| 1.4 | Project plan and WBS (this document) | **Done** |

### 2. Understand the original

| ID | Deliverable | Status |
|---|---|---|
| 2.1 | Map of the original install, file formats, multiplayer design ([`original-install-map.md`](reverse-engineering/original-install-map.md)) | **Done** (#2) |
| 2.2 | Rules spec: manual vs shipped game ([`manual-vs-game.md`](rules/manual-vs-game.md)) | **Done** (#3) |
| 2.3 | `.mob` archive reader and generic rule-table parser (`moo3-data`) | **Done** (#4, #5) |
| 2.4 | Typed rule views: galaxy, star lanes, habitability, races, tech | **Done** (#4) |
| 2.5 | First pass on `moo3.exe`: layout, class names, RNG, network layer ([`exe-first-pass.md`](reverse-engineering/exe-first-pass.md)), survey scripts in `tools/re/` | **Done** (#6) |
| 2.6 | Ghidra: turn-processing order (`tGameStateProcessGameTurn`) ([`turn-and-multiplayer.md`](reverse-engineering/turn-and-multiplayer.md)) | **Done** (#8) |
| 2.7 | Ghidra: command buffer format, encryption and message framing ([`turn-and-multiplayer.md`](reverse-engineering/turn-and-multiplayer.md)) | **Done** (#8) |
| 2.7a | Ghidra: order (command) format, object IDs, espionage phases, aging-the-galaxy order, key generation ([`orders-espionage-aging.md`](reverse-engineering/orders-espionage-aging.md)) | **Done** (#9) |
| 2.7b | Ghidra: economy formulas: modifier stack, DEA capacity and output, population growth, migration ([`economy-formulas.md`](reverse-engineering/economy-formulas.md)) | **Done** (#11) |
| 2.7c | Ghidra: government, tax and unrest formulas, research spending, names for the 104 command types ([`government-unrest-research.md`](reverse-engineering/government-unrest-research.md)) | **Done** (#12); 21 order types still unnamed |
| 2.8 | Ghidra: combat rules via `tQuery_*` classes: fixed-point maths, shield/armor/hull damage order, weapon stat columns ([`combat-and-columns.md`](reverse-engineering/combat-and-columns.md)) | **Done** (#10); round loop and targeting still open |
| 2.9 | Ghidra: which code reads which spreadsheet columns ([`combat-and-columns.md`](reverse-engineering/combat-and-columns.md)) | **Done** (#10) |
| 2.10 | String tables (`wStrings.mob`, UTF-16) loader (`moo3_data::strings`) | **Done** (#13) |
| 2.11 | Ship designs (`.shp`) reader (`moo3_data::ships`, [`ship-designs.md`](reverse-engineering/ship-designs.md)) | **Done** (#14); some numeric fields still unnamed |
| 2.12 | Two-PC LAN test of the original's multiplayer, packet capture on port 25711 | Not started |
| 2.13 | Resolve the "Not confirmed" rules list by testing the original | Not started |

### 3. Core simulation (`moo3-sim`)

| ID | Deliverable | Status |
|---|---|---|
| 3.1 | Galaxy generation from real `GalaxyConfigurations` and `StarLane` presets ([`galaxy-generation.md`](reverse-engineering/galaxy-generation.md)) | **Done** (#18, #19, #20, #21): star layout, ordering, black holes, neutron stars, star lanes, off-road links, wormholes, nebulae, a system for every star, and starting positions (Orion, Antaran X, empire home stars) ported from the original. Moving each empire's best-scoring system to its start (needs habitability scoring) goes to 3.5 |
| 3.2 | Turn pipeline with the original phase order and a per-turn state hash | **Done** (#16): phases are placeholders until 3.4 onward fill them; golden hash checked on all three OSes |
| 3.3 | Command model: every player and AI action is a serialisable command | **Done** (#16): first commands only (controller, name, resign); the enum grows with each system |
| 3.4 | Systems, planets, moons, habitability, homeworld setup ([`star-system-generation.md`](reverse-engineering/star-system-generation.md)) | **Done** (#17): stars, planets, moons, regions and homeworlds ported from the original (`moo3_sim::system`); asteroids, nebulae and placing homeworlds in the galaxy move to 3.1, scoring habitability per species to 3.5 |
| 3.5 | Population growth and species ([`population.md`](reverse-engineering/population.md)) | Done (#22, #23): climate classes, population limits and growth ported from the original; each empire has a race and a homeworld at its starting star, and population grows every turn. The original's galaxy-wide home-system swap needs the AI's region evaluation (DEA formulas) and is noted in the doc; migration and food come with 3.6 |
| 3.6 | Economy: DEAs, production, overdrive bands, budget, interest ([`economy-tables.md`](reverse-engineering/economy-tables.md)) | **Done**: `DEATables.txt` loaded the way the original reads it (#24); the per-turn economy (planet turn, jobs and staffing, region output, area capacity, efficiency and output) mapped in [`economy-turn.md`](reverse-engineering/economy-turn.md) (#25); modifier stack, homeworld areas, staffing and each region's output ported (#26); food feeding growth (#27); industry against the planet's stocks and each planet's gross product (#28). Taxes, the treasury and planet spending need the government's tax rates and spending settings, so they move to 3.8, which comes before 3.7: research points come out of planet spending ([`economy-turn.md`](reverse-engineering/economy-turn.md), #29). New economy areas are built through the planet's improvement queue, paid by spending category 1, and placed in the region the AI's score picks (pass 60). An empire's planets share food and minerals each turn, first within each system and then across the empire, so a colony with no farms is fed (pass 63). Homeworld buildings, with their jobs and effects on the planet and on their own area (pass 91). Ordering a building: where it goes, its cost and turns, and finishing it (pass 92). The planet governor chooses buildings as well as areas, priced by the modifiers' scale factors (pass 93). Region buildings' values reach their whole region, and their jobs count (pass 97). The three build queues match the original's: military (ships, ground units, defences) paid by category 1, planetary by 2, improvements by 3, and a building goes in its class's queue (pass 98); the planet governor fills the planetary queue too (pass 99). Category 4 pays for terraforming, which moves a planet's climate toward its race's ideal, and upkeep lets it drift back ([`terraforming.md`](reverse-engineering/terraforming.md), pass 100). Computer planets set their own spending shares: a military band from the war footing, the queues', research's and terraforming's wants, and weighted rounds when money is short ([`planet-governor.md`](reverse-engineering/planet-governor.md), pass 101). The governor scores the seats and keeps the original's limits on what a planet may queue: one of each planet building, `System` and `Imperial` buildings only on a system's main planet and the capital, and the bases' and ship yard's allowances (pass 102). A planet in debt pays 8% interest on it each turn, and savings earn none (pass 103). Left for later: pollution clean-up and the planet's fixed costs and transfers, and the timed-game interest adjustments. |
| 3.7 | Research and tech tree ([`research.md`](reverse-engineering/research.md)) | **Done**: research points come from planet spending (#33); the split across schools and fields, field levels and their costs, and the AI's split each turn (#34); each empire's own tech tree and the application projects: which open, their cost and rate, full funding and completion (#35); overruns, discoveries and the completion bonus (#36); what a finished technology gives the empire, read by the economy and research (#37); population growth and limits read the race's and technologies' modifiers (#38); a person's research orders: funding and school and field sliders (#39). The research AI's own choices (`tAIResearch`: target technologies, slider nudges, re-balancing; it issues orders 57 and 58 like a player) move to 5.8 |
| 3.8 | Government, unrest, forced labour ([`government-unrest-research.md`](reverse-engineering/government-unrest-research.md)) | **Done**: starting government, the empire's tax split, the viceroy that sets each planet's tax rate, and planet taxes into the treasury (#30); each region's unrest score and state, tax and oppression unrest, and what each unrest state does to output (#31); starvation unrest and a map of the other causes (#32); each planet's own budget from its own tax, the empire rate into the treasury, and research bought in price tiers (#33). Build queues (pass 98) and debt interest (pass 103) are ported under 3.6. Forced labour: each empire takes labourers from its planets' people, hands them to areas with room by the original's lottery, loses some each turn, and each one adds a tenth of the slave oppression to its area's capacity ([`forced-labour.md`](reverse-engineering/forced-labour.md), pass 104); robots and special sites that make labourers are left out (the shipped data makes no robots, and regions have no special sites yet). Changing government, oppression and slave oppression by order, with five turns of `GovChange` unrest after a change of government; military-spending unrest is never applied by the original, so there is nothing to port (pass 105). Left for later: piracy unrest (it needs each empire's system objects and their security) and the harvesters' unrest (it needs harvester races eating other peoples) |
| 3.9 | Ship design, shipyards, task forces, movement on lanes and wormholes ([`ships-and-task-forces.md`](reverse-engineering/ships-and-task-forces.md)) | **Done**: each empire's starting designs, ships and task forces, and the task-force builder (#40); travel costs, task-force speed, waypoint orders and movement each turn (#41); colony and outpost ships landing (#42); the planet ship queue and the ships it builds (#43); adding and deleting designs by order (#44). Guarding a system, combat on arrival and the AI's use of fleets come with the combat and AI items (5.x); the planet improvement and ground force queues with the rest of planet spending (3.8) |
| 3.10 | Fog of war as per-empire scan snapshots ([`fog-of-war.md`](reverse-engineering/fog-of-war.md)) | **Done**: which stars each empire has explored, the lanes it knows, and its scan level of each planet, raised by owning a planet and by task forces reaching a system (#45); what each scan level shows of a planet (#46); sensor ranges traced and documented for the client and AI that read them (#47). Espionage scans come with 5.x espionage |
| 3.11 | Leaders and personnel ([`leaders.md`](reverse-engineering/leaders.md)) | **Done**: entourage leaders hired by chance each turn, their lifespan and modifiers (#48); every empire's ruler rolled from the personality weights, and its plain second leader (#49). Planets, task forces and the other empire jobs get plain leaders, which give no modifiers; their ability is read by the systems that use them (combat, AI, 5.x). Leader names (a letter-by-letter generator that learns from `wsLeaderNames.txt`) were ported with 6.4, where they are shown |

### 4. Multiplayer (hard requirement)

| ID | Deliverable | Status |
|---|---|---|
| 4.1 | Protocol design doc: lockstep, command buffers, commit/reveal of orders, hashing ([`multiplayer-protocol.md`](design/multiplayer-protocol.md)) | **Done** (#15) |
| 4.2 | Desync detection: state hash and RNG draw counter compared every turn | **Done** (#50): per-subsystem and per-empire hashes, the turn's draw count in the hash, comparison naming where two machines differ, a short history of hashes, the desync report, and `--verify` in the headless runner and CI. Sending the hashes is 4.3; repair by resync is 4.6 |
| 4.3 | Transport crate: TCP host/client, `TCP_NODELAY`, versioned messages | **Done** (#51): `moo3-net` with frames and size limits, every message body the design defines, the handshake that refuses another protocol, build or rule files, commit hashes and salts, and a loopback test playing one turn of commit, reveal, orders and hashes |
| 4.4 | LAN discovery and direct IP join | **Done** (#52): UDP probe and answer on the game's port with the game's name, seats and TCP port, a host beacon that answers with the current seats, and typed addresses for a direct join. The screens that use them are 6.6 |
| 4.5 | Lobby: choose empires, settings, chat (all / allies / enemies / one) | **Done** (#54): seats (open, closed, AI, person) with race, starting area and ready flags, the host's settings, the lobby messages and the start message every machine builds the same game from, and chat routing. Allies and enemies come from treaties in 5.3; the lobby screen is 6.6 |
| 4.6 | Resume from save with host-to-client save copy | **Done** (#55): saves as replays (the start message and each turn's orders, with the state hash after each turn, checked on load), sent to clients in `Resync`. Snapshot saves come with 7.1 |
| 4.7 | Disconnect handling: drop to AI, rejoin, host migration so host loss doesn't end the game | **Done** (#56): heartbeat drop detection, the roster every machine keeps, AI takeover and rejoin as system orders, and the next host chosen by lowest connected empire. The AI writing a dropped empire's orders waits for 5.x |
| 4.8 | Shared real-time space combat: lockstep tick or host-authoritative mode | Not started (needs 5.x combat) |
| 4.9 | Internet play: self-hostable relay/lobby to replace GameSpy, NAT traversal | **Done** (#57): a `moo3-relay` program; hosts open rooms with a short code, players join with it, and the relay joins their connections, so no one needs an open port. Direct UDP hole punching is left for later |
| 4.10 | Multiplayer soak test: several headless clients play to the end with no desync | **Done** (#58): the turn exchange for host and clients, a `Desync` message, and a soak where several machines play over sockets with every order and hash checked (headless `--players N`, 300 turns with four machines in CI). Playing to a victory waits for 5.7 |

### 5. Conflict, politics and AI

| ID | Deliverable | Status |
|---|---|---|
| 5.1 | Space combat resolution (weapons, shields, damage order, missiles, fighters) | In progress: combat rules load (#59); weapon fire ported (#60); shields, armor and hull (#61); design weapons (#62); design defenses (#63); provisional auto-resolve (#64); find battles and space combat in the turn, missiles, fighters (local, waiting for CI); the real-time battle's stages, attacks, shooting and time limit traced, and the time limit ported (pass 90); planets fight with their buildings and their owner's best parts (pass 94) |
| 5.2 | Bombardment and ground combat | Done locally, waiting for CI (what is left needs buildings, special attack technologies or the AI, 5.8): turn steps scoped, ground unit tables loaded, the AI's troop mix and next troop, militia a planet raises, a unit's base stats, how a battle opens, its rounds and how it ends, a unit's stats in battle and on the battlefield, how each side is set up and where they fight, a whole battle end to end, bombardment's toll on troops and people, troops on planets and transports, the landing order, ground battles in the turn, the empire's unit pool and the orders that load or garrison troops, recruiting through the planet's ground unit queue, what transports carry, the bombard order and its strength, battle plan orders, bombardment, events and ground battles knocking down buildings and areas (passes 95 and 96) |
| 5.3 | Diplomacy messages and treaties | Done locally, waiting for CI: relations, contact, base relations, the turn's drift, war lapse and enforced peace (pass 44); messages and declaring war (pass 45); peace offers, treaties, answers and the AI's answer (pass 46); war losses (pass 47; a conquered planet's value since pass 108); trade agreements (pass 48); sanctions, embargoes, ending agreements and tribute (pass 49). Left for later: gifts, demands and exchanges of items (notes in pass 50; they need planet values and wait for the AI, 5.8), `Threat`, counter-offers (the AI's own messages followed in 5.8, pass 69) |
| 5.4 | Orion Senate, laws and votes | In progress, local while CI is blocked: seats, votes, the senate's trade, bills, laws, punishments and elections, with orders to propose, second, vote and choose a president (pass 51). The New Orions' seat and the diplomatic victory followed in 5.6 and 5.7. Left: the AI's senate play (5.8, done in passes 68 to 70) |
| 5.5 | Intelligence and spies | In progress, local while CI is blocked: the intelligence budget, recruiting, upkeep, orders to insert, extract and retire, luck, and the turn's five spy phases with every die-roll chain (pass 52). Left: what missions do, scandals, disinformation, moles and rings, operation points, the AI's spies (5.8) |
| 5.6 | Random events, Antarans, New Orions | In progress, local while CI is blocked: random events (how many, whose, good or bad luck, the weighted pick, durations, empire and planet modifiers, free and sabotaged research, collateral damage) and the power ranking they read (pass 53); Antaran expeditions: the order that sends one, its countdown, the three lottery phases, lost ships, its score, and the five artifacts that open the Antaran technologies (pass 54). The New Orions traced (pass 55) and ported as empire 0, with players from 1: home at Orion, seat 2 and the presidency, the Antaran and other technologies (pass 57). Left: their designs and Antaran field levels, the Guardian (an empire in slot 32 guarding big planets in the Antaran X systems) and planet specials (artifacts on planets), their military AI (5.8) |
| 5.7 | Victory conditions and endgame | In progress, local while CI is blocked: the three wins (conquest, the Antaran technologies, the senate's presidency) with their settings, and empires dying when they have no planets or resign (pass 56). The New Orions count for conquest and never win by presidency or by the technologies they start with. Left: the bankruptcy death |
| 5.8 | AI by ministry, issuing commands like a player; difficulty levels | In progress: where the AI runs (each computer empire's AI player, in slot order, while orders are gathered), its ministries, the capital check and the research ministry are traced (pass 58, [`ai.md`](reverse-engineering/ai.md)). The research ministry's sliders are ported (pass 59): each turn a computer empire nudges its field and school sliders, brings them back to 100 and orders them with a fresh split of its points (the new `SplitResearch` order). The capital check is ported (pass 106): an empire that loses its capital makes another planet the capital. The planet governor, which picks what each planet builds, is traced (pass 61, [`planet-governor.md`](reverse-engineering/planet-governor.md)) and ported for economy areas (pass 62): computer empires now order farms, mines, factories and the other areas themselves. The military ministry's colony ships are traced and ported (pass 64): each idle settler task force draws an unowned planet the empire has scanned, weighted by its worth to the race and the empire's position around it, and is sent to settle it. Its scouts are ported too (pass 65): up to four reconnaissance task forces head for unexplored stars near its colonies. It orders ships and troops at its colonies (pass 66): colony ships, transports, warships or ground units are drawn by how short its reserves are, and a design by hull size. New colony ships form colony task forces (pass 67, with a new `FormTaskForce` order) and go on to settle. The home ministries only fill their own leaders' jobs, which changes nothing in the port; computer empires second bills, vote and back a president in the senate (pass 68). The foreign office's view of each relation is ported (pass 69): computer empires send each other pronouncements, peace offers, treaties and trade agreements, weighed by their checks and interest rolls (threats, alliance obligations, gifts, demands and exchanges are left out). Its senate proposals are ported too (pass 70): commendations, condemnations, punishments, lifting them, and membership for allies, one drawn each turn a member chooses to propose. Each computer empire keeps a border policy towards every other empire (pass 71): quiet front, defensive front or total war, reset when the stance changes and redrawn each turn by its casus belli. Its warships defend its systems (pass 72): enemy task forces at its stars are weighed by their hulls and research, free warship task forces are sent there and new ones formed from the reserve, with a duty the AI keeps on each task force (new `SetDuty` and `FormTaskForceFor` orders). They attack (pass 73): an empire they fight and do not keep a quiet front with is drawn by casus belli, stance and border policy, then one of its systems they know. They spend the reserve above what they keep on new task forces for it, and send every free task force against a target. They send troops after the attacks (pass 74): their transport capacity is shared over the systems they attack, and each gets armies built from the troop pool by the original's formation rules, aboard new transport task forces. Its defense runs in both of the original's passes (pass 75): short of 1.5 times a threat, it takes attackers and the defenders of later systems, and after the attacks it defends again for three times each threat. Outposts were read (pass 76): a computer empire never sends them, as only a person's outpost targets feed them. The AI's ship designs are traced (pass 77, [`ship-designer.md`](reverse-engineering/ship-designer.md)): every 16 turns a computer empire redesigns the missions its new technologies touch, through the same designer a person uses. Designs can now be written back in the `.shp` format and their totals worked out from their parts, exactly as the premade designs store them. The catalog of parts an empire knows, a new design's frame, engines at a chosen speed, shields with a generator size, names and the checks before a design is added follow (pass 78), then the auto-design for scouts, transports, colony and outpost ships (pass 79) beam warships (pass 80), missile ships (pass 81) and carriers (pass 82), redesigned every 16 turns (pass 83); they land troops on and bombard enemy colonies (pass 84) and garrison their own planets from the troop pool (pass 85), weighing each planet's value (pass 86), and disband their idle task forces (order 79, pass 87); every empire gets its government's, footing's and oppression's modifiers each turn, and computer empires the difficulty's (pass 88); computer empires set their war footing from their total-war and quiet fronts (pass 89) and their oppression to what their species expects (pass 107; they never change government or slave oppression) |

### 6. Frontend (wgpu + winit)

| ID | Deliverable | Status |
|---|---|---|
| 6.1 | Choose the graphics/windowing library: wgpu + winit ([decision](decisions/graphics-library.md)) | Done |
| 6.2 | `moo3-client` crate reading sim state and sending commands | Done: wgpu 31 + winit 0.30. A GPU-free library (map camera, the scene built from the state, a session that queues the player's orders and ends turns) and a window that draws the galaxy map (stars, lanes, empires' systems, task forces) with pan, zoom and end turn; `--screenshot` draws it offscreen. No text or screens yet |
| 6.3 | Asset loaders: graphics, 3D objects, sound, music, fonts, UI layouts (`DataTags`) | In progress. Done: where each asset archive is (`Install::graphics_mob` and the rest), `fonts.txt`, AIFF sound (every sound and voice in the install parses), PNG pictures (all 1,858 are PNG) and text drawn in the game's own Eurostile fonts; the client shows them in a turn bar with the empire's flag. Screen layouts (`DataTags`) read too ([`ui-layouts.md`](reverse-engineering/ui-layouts.md)): all 43 files, 32,000+ nodes, as rect trees with their pictures and texts; the client draws one with `--layout`. Music (`moo3_data::music`: tracks by race family, mood and race code from `musicInfo.txt`) and `.ifl` animations (frame lists; layouts show the first frame) read too. Left: sound and music playback (needs an audio output library) and the 3D objects (`.vsx`), which move to 6.5 with the 3D scenes |
| 6.4 | Main screens: galaxy map, planets, empire, research, ships, diplomacy, Senate | In progress. The main game frame (`MainUI_Screen`) is drawn over the map, scaled to the window, with the turn, treasury, food, minerals, industry and research filled in. Its bottom buttons open their screens: the planets screen (`Planets_Screen`) lists the empire's planets with population, food, minerals, industry and unrest, sorts them by its PRIMARY and SECONDARY boxes; a click on a planet opens its information screen (`Planet_information`: owner, size, ratings, people, production and need, unrest, its revenue, bank and economy areas built and planned, with previous and next planet; its PLANETARY INFRASTRUCTURE panel lists the regions and queues a picked economy area or building, orders `BuildArea` and `BuildBuilding`), and a right click picks its star on the map; every other button opens its screen's layout too (technology, finance, empire, personnel, foreign office, shipyards, victory), with the game's run-time placeholders left out and `%value%` numbers filled where the sim has them. The technology screen lists the schools (funding, points), the research items being researched (funding, turns left) and the research points; a click on a school raises its funding a step (a right click lowers it), sent with the turn as order 57, and a click on a research item steps its funding (order 18, up to crash). Its MATRIX tab lists a school's fields (funding, level, progress), picked with the school buttons, and a click steps a field's share within its school (order 58). On the map, a click picks a star and the original's target marker and system name (`GalaxyLevel_SystemInfo`) follow it; a right click on another star sends your task forces at the selected star there (order 64), and queued and current routes are drawn. The selected star also opens the original's system panel (`SectorLevel_SystemInfo`) with its planets, once explored, and your task forces there; a click on a planet with no owner sends your colony task force there to settle it (order 73), and the line reads Settling until it lands; a click on one of your own planets opens its build list (`PlanetBuildQueue`), which shows the ships and ground units it is building and orders one of a picked design or ground unit (order 61); new ships wait at the star as free ships until DEPLOY TASK FORCE puts them in a task force (a colony ship on its own, the rest by the first mission they can make), or CREATE GROUND TRANSPORT forms a transport with as many waiting ground units as they can carry, to defend the star. When playing, the map shows what your empire knows: every star, but only lanes with an explored end, owners only of planets you have scanned, and other empires' task forces only at stars where you have a task force or a planet (the original's sensor ranges are never read: no code calls the planet's sensor). The TURN button ends the turn, and the SITREP button opens the report of what changed for you in it (refused orders, planets won and lost, task forces arrived, research levels, debt), found by comparing the state before and after since the sim raises no report events yet. A screen's own CLOSE button closes it. The foreign office matrix shows your empire and each empire you are in contact with, its relation in the legend's words (alliance to at war) and how warm it is, joined to you by its line. Its DIPLOMACY tab lists the empires in contact with their stance and waiting messages; for a picked empire, View Incoming Messages answers one (a click accepts, a right click refuses, order 88) and Initiate New Diplomatic Exchange sends one of the messages the sim can send (order 90), both at `State` emphasis. The shipyards list the empire's current designs with hull size and cost, and their NEW DESIGN tab steps through ship size, class and mission, AUTO-BUILD makes a design from them with the computer's designer, and CONFIRM DESIGN adds it (order 54); adding parts by hand is not wired. The personnel screen shows the ruler (name, rank, race, ability, ambition, clout, luck, style, personality) in place of the layout's made-up sample leader. The finance ledger shows the original's seven income and nine expense lines and its four balances. The sim takes the budget tab's orders: the empire and system tax rates (orders 4 and 5) and the spending policy (order 22 with setting 1), which sets how far planets spend toward their budget. The budget tab is drawn: its policy list opens each policy's panel, whose radio buttons set the war footing and spending policy, and whose spinners step the empire and system tax rates; the four spending sliders set the budget items (order 60): additional research buys research points above what the planets bought, military grants are paid, and the unrest item is paid but, as in the original, buys nothing (its reduction is cleared before unrest is worked out). The empire screen's policy categories open their panels: the oppressometer and forced labour sliders show the setting and the low and high marks for your species and step with the arrows (orders 48 and 49), and the government box steps through your series and Change sends it (order 47); each panel's description comes from the game's strings. Rulers are named as the original names them, letter by letter from what it learns from `wsLeaderNames.txt` ([`leaders.md`](reverse-engineering/leaders.md)), with a nickname and a title. The victory overview analyses an empire you have met (the first, until a click on the empire box steps to the next; a right click steps back) (species, government, Senate seat, interest rate, strongest allies and worst enemies), your relation with it and your unrest, and both sides' ship counts. Stars are named as the original names them, and planets after their stars (`Exis III`). Next: the other screens and orders from the screens |
| 6.5 | Space combat view | Not started |
| 6.6 | Multiplayer screens: lobby, wait screens, chat | Not started |
| 6.7 | Video (Bink) playback or skip | Not started |

### 7. Polish and release

| ID | Deliverable | Status |
|---|---|---|
| 7.1 | Save and load (our own format) | Not started |
| 7.2 | Settings and preferences | Not started |
| 7.3 | Performance on large galaxies (200 stars, 8 players) | Not started |
| 7.4 | Parity test suite against observed behaviour of the original | Not started |
| 7.5 | Import of original `.gam` saves (optional) | Not started |
| 7.6 | Installer or packaging for Windows | Not started |

## 5. Next up

1. The main Ghidra passes are done, including 2.7c. 2.10 and 2.11 (string tables, ship designs) are next; 2.12 and 2.13 need the original game running on two PCs.
2. Write 4.1 (protocol design) and build 3.2 and 3.3 on it, so the sim is
   multiplayer-shaped before it grows.
3. Then fill in the core sim (3.4 onward) from the data tables.

## 6. Risks

| Risk | Impact | Mitigation |
|---|---|---|
| Rules missing from the data need heavy disassembly | Slower phases 2 and 3 | Prioritise Ghidra on turn order, combat and AI; test the original for the rest |
| Desyncs in multiplayer | Unplayable MP, the original's main bug class | Determinism rules, state hash per turn, MP soak test in CI |
| Real-time combat in multiplayer | Hangs, as in the original | Design 4.8 early; host-authoritative fallback |
| NAT blocks internet play | Only LAN/direct IP work | Relay server (4.9) |
| Original files leak into the repo | Legal exposure | Runtime loading only, fixtures in CI, review every PR |
| Graphics choice made too late | Frontend rework | Strict core/sim vs client split; decide at the start of phase 5 |
