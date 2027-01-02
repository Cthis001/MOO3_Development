# Situation reports (sitreps)

What the turn tells each empire: the SITREP screen's list. Traced from
`moo3.exe` (`tSitrepReporter`, the poster `0x587b30`) and the shipped
tables.

## The tables

`Sitrep.txt` defines the report kinds. Its `Definitions` name the keys a
text fills in: `%race1%`, `%race2%`, `%REPORT` (the `ReportType` table),
`%subject%`, `%value1%` and `%value2%`. `Sitrep Formats` has the one row
`%REPORT`. `ReportType` has 291 rows, keyed by the name the code posts
them by (`SpecialDiscovered`, `LostPlanetPopDown` ...), with:

* `Type`: `New`, `Continuing` or `Ending`;
* `Priority`: `Green`, `Yellow`, `Red` or `Event`;
* `Class`: the filter group (`Reg`, `TF_BUILT`, `TECH_BRKTHRU`, `SPIES`,
  `MILT_CONST`, `CONST`, `MIGRATE`);
* `Icon`;
* `TextTag`, `TextTag2`, `TextTag3`: three `wStrings` ids, three ways of
  saying the same thing (`SPDSC01`: "%Value2% special has been
  discovered on planet %Value1%.").

`SitrepFilters.txt` has the urgency and centralisation values the
filters use.

## Posting a report (`0x587b30`)

`0x587b30(name, 0, args, 0, -1)` does nothing unless the reporter is on
(`+4`). It looks the row up (`0x587d50`, through the query engine's
`Sitrep` table): the priority string becomes an index (green 0, yellow
1, event 2, red 3, else 4), with the type, the class and its category.
The report is filed (`0x5879a0`) as a `0x80`-byte entry on the list at
`+0x44`/`+0x48`: the name, two numbers, four strings and a flag (`+0x78`).
A report is not filed when that priority's list already holds one of the same
name with the same finished text: three colony ships that land on one planet
make one line, as `ColonyShipLanded` has one wording (QA 134). A row with
several wordings can still repeat when the picks differ. The port does this as
it writes the list out (`sitrep::file`).
The report is also kept on a second list whether or not it has a row (who reads
that one is not traced).
The text is one of the row's three, picked with C `rand()` (`0x7bc1f0`)
by the statement generator: `tSitrepReporter` slot 8 (`0x5cc4c0`) picks
the `%REPORT` column as `rand() % (columns - 4) + 4` (the row's seven
columns less `Type`, `Priority`, `Class` and `Icon`, so one of
`TextTag`..`TextTag3`) and keeps the pick in the report's `+0x78`, so a
report reads the same each time it is drawn. Slots 3 and 10
(`0x5cc000`, `0x5cc1f0`) put the report's values in for `%EVENT%`,
`%RACE1%`, `%RACE2%`, `%SUBJECT%` and `%VALUE1%` to `%VALUE3%`.
The pick is saved: it is the last byte of a report in `SITREPSV`, which
`0x588430` gives back to `0x587b30` for `+0x78` (`0xff`: not drawn yet). So
a loaded save shows the wordings it was saved with, in the port too
(`sitrep::saved_pick`): QA's save of turn 205 has 6 for its new spy, the
row's third text. In the long game's saves the byte is 4, 5 or 6 for 1,120
reports and `0xff` for 3.
For a turn played on, which of the three a report shows is random in the original
and cannot be matched: the visual QA (plan 8.6) saw `StlTch01`
("Our counter espionage agents inform us...") where the port showed
`StlTch03`, and `DIPLO006` where it could show `DIPLO004` or `DIPLO005`,
all three texts of one row. Each comes a third of the time: the saves hold 17,096,
17,159 and 17,452 lines with the first, second and third
([figures](../plans/accepted-offer-wording.md)).

The four strings of the args block are at `+0x10`, `+0x28`, `+0x40` and
`+0x58`. A planet's link (`0x587170`: `<H>` with its `planetID` and
`itemID`, the planet's name shown) goes in `+0x28`, which is `%Value1%`
for `SpecialDiscovered` (`0x6c47d0`: the special's name in `+0x40`) and
`%Value2%` for `SPLINCOL` (`0x6c57e0`: the planet in `+0x40`, the race in
`+0x28`). So `+0x28` is `%Value1%` and `+0x40` `%Value2%`. A technology's
link is `0x587410` (`<H>` `<Research>` with `TechAppID`, `TechName`).

Every caller posts only when the empire is the local player
(`[0x9d8d94] +2`), so each machine keeps its own player's reports. There
are 120 calls. The most are in the combat results (14 in
`tCombatResultsForPlayer`), the senate, the colony and outpost ships
(`0x462bc0`), the random events' effects (`0x67xxxx`), the specials, the
ownership check (`0x69c8b0`) and the Guardian.

## What the port reports so far

`moo3_sim::reports::Report` names its kind and its values
(`reports::Value`: a planet, star, empire, string id, technology,
species or number). The sim raises a report for every empire, since it
has no local player; they wait on `GameState::reports` and go out with
the turn in `TurnReport::reports` (those raised while the game is made
come with the first turn). Reports for the Guardian (it finds its own
planet's specials) are dropped. They are not part of the state hash.

* **Random events** (each effect's slot 4 on its first turn, with the
  row's `Sitrep`): empire modifiers tell the empire and planet modifiers
  whoever holds the planet by then, naming it (one slot 4 for both,
  `0x67ebc0`; none of the empire texts has a value), research and sabotage
  name each project's technology (`0x67f1e0`, `0x67f9f0`), collateral damage
  names the planet hit (`0x67fe00` passes the planet to `0x587170`), and says
  nothing when there was none to hit. Leader modifiers and the entourage post
  nothing here. A spy mission of class `EvEmpMod` tells its target the same
  way. Until QA item 328 (2026-12-27) the port left out the empire
  modifiers' reports, more than half of all events, and named the capital
  for collateral damage.
* **A special found** (`tSpecialImp` slots 2 and 3, `0x6c4680`,
  `0x6c47d0`): `SpecialDiscovered` with the planet and the special's
  name, before an event special loses its name
  (`specials::Found::Discovered`).
* **A splinter colony** (`0x6c57e0`): natives give `SPLINCOL` (their
  species, the planet); the finder's own people `SpecialDiscovered`; a
  splinter that only loses its name says nothing.
* **The ownership check** (`0x69c8b0`): a planet lost for want of people
  tells its owner (`LostPlanetPopDown`); a planet that a colony ship's
  people settle tells its new owner (`NewColony`). Outposts leave their
  planet unowned in the original, so they say nothing.

* **Colony ships** (`0x49aef0`, `0x4627c0`, `0x462bc0`): a planet another
  empire holds gives `ColonyFailedColonyExists` (a colony ship in the
  task force) or `OutpostFailedColonyExists` (an outpost ship), with the
  planet and its owner, each turn the task force tries; each colony ship
  that lands `ColonyShipLanded`; the first ship that finds no region
  `ColonyFailedNoRegion` or `OutpostFailedNoRegion` (one flag for both).
  `OutpostShipLanded` and `ColonyFailedGuardianPlanet` have no row
  ([original-bugs.md](../original-bugs.md), 22), so they
  show only in version 1.3 ([missing-reports-1.3.md](../plans/missing-reports-1.3.md)). An outpost ship that finds an outpost on the planet
  (`+0x1a8` set) tells `OwnedOutpostExists` with the planet and the empire
  that holds the outpost's region, or `UnownedOutpostExists` when nobody
  does any more; each such ship tells.
* **Space battles** (`tCombatResultsForPlayer` slot 11, `0x468970`): each
  side is told whether it attacked or defended a planet or fought over
  a system, and whether it won, lost or neither (`SBAttackWon`,
  `SBDefendLost`, `TheirPlanetDefenseless` and the rest), with the
  planet or star and its casualties: the value of its ships lost
  (ship `+0x80`) over its total, in percent, rounded and kept to 0 to
  100. With no winner it is `SBDraw` (time ran out) or `SBNoFight` (the
  missions called it off). The
  port takes the planet from the turn report's schedule (`Came::Fought` or
  `Came::Won` with a planet, `GameState::assault`); a planet nothing
  defended gives the two `Defenseless` reports, the second to its owner
  only: the owner's allies hear nothing. The value of a ship is its
  design's hull points; the casualties are the empire's own
  (`BattleRecord::casualties`).
  * **The result** (`0x46e320`, one for each side): a side is the attacker when
    its mission is Assault Planet, else the defender (`+0xe`); it won, lost or
    neither (`+0xf`); the planet had nothing to defend it (`+0xc`, the
    battle's `+0x183`); time ran out (`+0xd`). Without a planet (`+0x11`) it is
    a system report.
  * **Who is told:** every empire of the side (`+0x30`): the two that are
    hostile and the allies who joined, also one that had nothing in the
    fight, such as an owner of planets there when its ally's ships met the
    enemy away from them.
  * **The figure:** what is left of each side is counted per design
    (`0x526140`), ships that got away included. Lost over total is cut to
    1/65536, times 100, rounded. With no ships, or none lost, it is 0; a
    planet's own bases do not count. So a colony ship that gets away from a
    planet under attack gives "terrible defeat", 0 percent
    ([original-bugs.md](../original-bugs.md), 179). In version 1.3 an unarmed ship
    makes no battle of it: the planet is reported as defenseless.
  * A battle cut short because a player dropped out (`0x475d00`) tells nobody.
* **Ground battles:** one line to each side, attacker and defender, however it ended.
  It is not in the report table: the battle's end (`0x5978a0`) files it itself
  (`0x5879a0`, an event of no group with the picture `Infantry`), with its text in the program.
  "Your forces have fought a battle against the %empire% empire on %planet%. %result%"
  (`GSSRAttb`) or "... on %planet% against the invading forces of the %empire% empire.
  %result%" (`GSSRDefb`). The result, by `+0xa0`:

  | Result | Attacker | Defender |
  |---|---|---|
  | 99 | You have conquered the planet. | You have lost the planet. |
  | 1 and up | You have gained n regions. | You have lost n regions. |
  | 0 | Your invasion gained no ground. | Your defense held the enemy to no gains. |
  | -1 and down | You have lost n regions. | You have gained n regions. |
  | -99 | Your invasion has failed. | You have forced the enemy off the planet. |

  "1 regions" is the original's own. No line tells of troops lost. The text file's
  versions go by other ids (`GCSRAttb`, `GSSRDeff`), so the game does not find them.
  As the line has no row, a save does not keep it. Seen by QA after a landing on
  Pinell IV on 2026-12-26; this page said until then that there was no line.
* **A planet taken by invasion:** no line of its own. The
  branch of the ownership check that hands it over (`0x69c8b0`: every region
  another empire's) calls `0x6a2c40`, `0x6761d0` and `0x698280`, and only the
  first can tell anything: forces breaking up, and an empire destroyed. Nor is
  its unrest told that turn (`0x6aeb60` runs before, when its regions are
  Subjugated, 5). The next turn it is told as any planet's.
* **Antaran expeditions** (`0x464160`): each turn's outcome but nothing
  (`AntaranExp1` to `AntaranExp9`).
* **Contact** (`0x5bd720`): a new record gives `FirstContact`, contact
  made again after it was lost `ReestablishContact`, with the other
  empire. The original tells whichever of the two is the local player;
  the port tells both.
* **Unrest** (planet slot 358, `0x699150`, ends with `0x6aeb60`): every
  turn each planet whose worst region's unrest state is 1, 2 or 3 tells
  its owner (`Unrest1` to `Unrest3`); calm, revolt and subjugation say
  nothing. "Production on X has dropped due to unrest" is one of
  `Unrest2`'s three texts and "A case of minor unrest" one of `Unrest1`'s,
  so the two are one event in two states, not two events.
* **Research** (`0x55e740`, all through `0x55e910` with the technology):
  a project done is `TechProjectComplete`, or `TechPositiveOverrun` when
  its overrun's bonus gives its first field points (`0x55ec90`); then
  `TechOverrun` if it passed its overrun point this turn, with the turns
  left (0 when done), listed only when the overrun was a discovery (`+40`);
  then `TechPrototype`. After the projects, `0x55d3c0` tells
  `TechProjectVisible` for one that comes in sight, `TechProjectAvailable`
  for one that can be researched, and completes one that needs nothing. An
  artifact's technology is `TechProjectAvailable`; one captured or
  given `TechProjectComplete`. One from an event is
  told by the event's line alone (`0x67f1e0` completes it with
  `0x55fdf0(0)`, untold; until 2026-12-29 the port told both). Nothing is told while the game is
  made. The turns left are the points left at the project's rate; the
  original adds a small roll to its estimate (`0x560c50`). `TechStartProject`
  is never posted (`0x656390` always returns 0).
* **Spies** (`0x68dbf0`, `reports::SpyNews` in the original's order): the
  owner hears with the spy and the empire it is in (`0x68da20`); for
  reasons 2 to 11 the other empire hears the row with an `E`, with the
  owner (`0x68dae0`). A failure that ends with the spy slipping away names
  what it was doing (insertion, mission, extraction; nothing when the
  secret police were hunting it): the last argument of office slots 38 to
  45.
* **Construction** (`0x665470`, `0x665980`): each finished queue item, with
  the planet and what was built: `MiltConstructionComplete` for ships,
  ground units and anything the military queue made, else
  `ConstructionComplete`. The name (`0x665270`) is the design's, the
  area's (`DEANM`) or the technology's, and `" x N"` follows for more than
  one ship or unit.

* **Diplomacy** (a side's turn, `0x5b3a20`, with the other empire as
  `%Value2%`): enforced peace with 3 turns left (`EnforcedPeaceExpiring`,
  3 as `%Value3%`, which `Definitions` does not name) or just ended
  (`EnforcedPeaceExpired`); then each message read: a pronouncement that
  ends trade agreements, ends treaties or declares war
  (`BrokenTradeAgreement`, `BrokenTreaty`, `DeclaredWar`), or an answer
  to the side's proposal, refused, countered or accepted
  (`DeclinedOffer`, `CounterOffer`, `AcceptedOffer`).
* **The senate's bills** (`0x5c3c50`): every member but the proposer
  hears of a bill proposed (`BillProposed`), every member of one
  seconded (`BillSeconded`), with the bill (`0x587560`: its
  `OrionProposals` `Title` string with the empire it is about in for
  `%empire%`, `0x5c3b50`: "Diplomatic Isolation for ..."). A bill no one seconded posts
  `BillNotSeconded` to its proposer, which has no row
  ([original-bugs.md](../original-bugs.md), 22) and shows only in version 1.3
  ([missing-reports-1.3.md](../plans/missing-reports-1.3.md)), as does a
  proposal that passed (94). A bill that fails
  (`0x5c37c0`: not seconded or voted down, not one whose empire is gone)
  tells every member `BillFail`.
* **Elections**: when the term runs out (`0x5c24a0`) every member hears
  `SenateElectionStarts`, with the title `FOENWSEN` ("Senate
  President"); when the ballots are counted (`0x5c34c0`) `NewPresident`,
  or `PresReelected` when the president stays, with the president.
* **Wars and contact**: a war that lapses (`0x5b2420`) tells both sides
  `WarLapse`, and contact lost (`0x5bdb90`) `LoseContact`, with the
  other empire. The contact pass (`0x67b3b0`) drops contact when either
  empire has no senate seat and the other was not seen this turn (within two
  lanes or wormholes, see diplomacy.md), so an empire's
  line comes when the two no longer hold planets near each other, or when
  it leaves the senate or is put out of it (`0x5c4d00`,
  `0x5c4e00`, `0x5c4f00`, `0x5c0670`). The port does the same: in 200
  games from one turn-2 save, to turn 27, 12 lost a contact, each 5 turns
  after a bill for total war. The original's "lost contact" line on its
  turn 11 is such an expulsion, not a rule the port lacks.
* **Leaders**: an empire that hires an entourage leader hears
  `EntourageLeader` (`0x673340`), and `LeaderDied` when one's luck runs
  out (`0x68e800`), each with the leader's name; see leaders.md.

* **Empires destroyed**: when an empire loses its capital (`0x6a2c40`,
  a planet's loss, calls `tEmpire` slot 86, `0x675ec0`, when the planet
  is the empire's capital) while it holds fewer than two planets, that
  one included, and the planet goes to another empire, the conqueror
  hears `EmpireKilled` and every other empire in contact with the victim
  `EmpireDied`, with the victim. It also costs the conqueror
  `MoralOutrage` `CulturalGenocide` with every empire in contact with it
  (`0x5befa0`, by senate membership; halved when the two are of one
  species family and race, three quarters when of one family) and hands
  it the victim's artifacts (`0x464fc0`, not the New Orions'). The port
  runs this for ground conquest and for a planet breaking away to an
  heir (`0x6a2c40` with the heir; a planet that founds a new empire, or
  is lost to no one, goes through it with `0xff` and kills no one). The
  slot also keeps the planet's loss reason at `+0x88`, which is the death
  reason `0x4ae1b0` gets when the last planet is gone. That death tells
  every empire in contact `EmpireDied` unless its reason is 0, which is
  both resigning and a conquered capital: a conquest is told once, by
  slot 86, while an empire whose capital revolted to an heir is told of
  twice, as in the original. (Until plan 9.20 the port recorded one
  reason for all of these and told a conquest twice.)

* **Research** (`0x55cf00`): a field that completes a level tells its
  empire `TechTheoreticalComplete`, with the field and the level it
  completed (before the count goes up). A funded project at 90% of its
  cost or more and not done (`0x55e740`) tells it `TechPrototype`
  (SITRF007, "Good news! ... ready to enter the prototype phase"), with
  the technology, every turn it stays there (plan 8.6).
* **Money** (`0x654780`, step 8 of an empire's AI turn): with fewer than
  11 turns until the treasury runs dry (empire slot 281) the empire hears
  `EmpireBankrupt`, with the turns.
* **Revolts**: a planet that breaks away because every region with
  people revolts (`0x69c8b0`) tells its owner first (`RevoltPlanetLeft`,
  `0x6aeca0`, with the planet).
* **Exploring** (star slot 52, `0x6d7070`): the flag that posts
  `ExpEntireSystem`, with the star, is set by the end-of-turn star pass
  (`0x6d4bf0`), where a task force explores the system for its owner;
  a planet that changes hands explores without it.

* **Migration** (empire slot 223, `0x67cab0`, at the end of the ageing
  step): for each of its migration targets whose colony took immigrants
  this turn, the empire hears `TargetedMigration` with the planet and
  the people who came in thousandths, rounded. The original runs this
  for the player at the machine only; the port tells every empire with
  the planet as a target ([migration.md](migration.md)).
* **Bombardment** (planet slot 317, `0x6a5970`): before any damage,
  whatever the strength, the planet's owner hears `TheyBombarded` and the
  bombarding empire `WeBombarded`, each with the other empire and the
  planet. The call carries a report flag from its caller (planet slot
  316, `0x6a5880`, from `0x637720` and `0x43e2e0`); the port reports
  every bombardment ordered before the turn, and the first one at a
  planet in the bombardment phase. With the destroy flag the reports are
  `TheyDestroyed` and `WeDestroyed` (ported in pass 187,
  [ground-combat.md](ground-combat.md)).
* **Forces** (9.10): a task force disbanded into the reserve tells
  `TaskForceDisband` (`0x49c460`) with the longest wait of its ships, its
  name and its ships; a ground force broken up, on a planet, aboard or
  after a lost battle, `GroundForceDisband` (`0x59d920`) with the same for
  its units. So does every force on a planet that leaves its owner, by gift,
  revolt, bankruptcy, conquest or for want of people, but the heir's or
  conqueror's own ([breakaway.md](breakaway.md), "The forces there"). That
  is all a giver hears of a planet given away. One formed on a planet tells `GroundForceFormed` (`0x591970`),
  and a colony or outpost ship sent by a person's own ministry
  `ColonyTFChristened` or `OutpostTFChristened` (`0x6274c0`, `0x627e30`).
* **Leaders** (9.10): `EntourageLeader` (`0x673340`) and `LeaderDied`
  (`0x68e800`) with the name, made up from the row's species and race when
  the leader is hired (`0x640030`).
* **Scandals** (9.10): one of the three worst levels tells its target
  `CitizenFearT` (`0x689ed0`) with its capital.
* **Sabotage** (9.10): `0x55fd80` posts `TechOverrunRaceUnknown`, which has
  no `ReportType` row, so nothing shows.
  A task force formed by hand tells `TaskForceFormed` with its star: order
  47 carries a flag (`+0x30`) that every ministry sets and only CREATE TASK
  FORCE leaves 0 (`0x5a27d0`, its callers; `0x61d170`), so saves of
  auto-played games have none. A colony task force the person's own
  ministry gives up on tells `ColonyTFDisbanded` with the star (`0x65b200`;
  see [ai.md](ai.md), "Scouting").

The home systems' finds are not reported (2026-12-24). The report list
is shut as a game is made (`0x587990` at the start of `0x4c62d0`, open again
by `0x587980` at its end), and while it is shut `0x587b30` adds nothing.
Not known: what `[0x9d8d94] +0x8c`, which the specials' reports also need, is.

## The order of the list

Nothing sorts it. A report goes at the end of its priority's list
(`0x5879a0`); the screen joins red, events, yellow and green
(`0x5880b0`, `0x457190`). The lists are emptied as the map is left at END
TURN (`0x587ca0`, from `0x4d0760`). `SITREPSV` holds one more list, of all
reports as posted. So the order is that of the turn, read in the code and
found in every one of 98 original saves:

1. The orders (`TaskForceFormed`).
2. Empire by empire, its research (`0x55cf00`), then slot 78 (`0x6777c0`):
   what the military cannot keep up (`0x632850`); sector by sector (slot 45,
   `0x6c34a0`) the task forces marked to disband, each after the ground
   forces aboard, the marked ground forces, then the planets (`0x69be90`):
   what each scraps for want of money, then what its military, planetary and
   improvement queues finished; then `SpyBuilt`; then what military grants
   finished (`0x633990`).
3. The spies' phases, battles, bombardment, ground combat.
4. Ageing (`0x4ac190`): random events; empire by empire worn out spies,
   leaders who died, colony ships (the systems' own, then task forces'),
   contact, a leader hired, Antaran expeditions; star by star each planet's
   revolt damage and unrest, then what is found there, the whole system last;
   star by star the ownership check; the senate, the relations,
   `PendingMessages`; `TargetedMigration`; the empires' deaths.
5. On the map, the person's own AI turn: task forces christened or given up,
   ground forces formed, `EmpireBankrupt`.

Planets come in the order the empire gained them (its sectors' systems and
their planets as saved): 67 saves of the KLACKON game have no exception. The
grants' items come in the order they finish, which the dice decide.

**In the port** (2026-12-25): some of these steps run at another time, above
all the planets' spending, which the port does as the galaxy ages. Each part
of the turn notes the original's step its reports belong to
(`reports::Step`), and `reports::Steps::sort` puts them in order as the turn
ends. Reports are in no hash and no rule reads the order, so saves are not
touched. Left: the port has no sectors, so all disbands come before all
construction (they have different colours), and what the intelligence
agreements reveal comes after the relations' reports.

## When it empties

`0x587ca0` empties the reporter's lists. It has two callers: the map's state as it ends
(`tGameStatePlayingGame` slot 6, `0x4d0760`, when the player ends the turn) and loading a
save (`0x588430`, which then posts the saved lines). So what a person's own AI turn told
on the map (`EmpireBankrupt`) goes with that turn. The port does the same:
`GameState::advance` starts with no reports, and a game that opens lists its own at once.

## When it opens by itself

As the galaxy map comes up, `0x450220` counts the reports that the list would
show (`0x5880b0`: red, events, yellow and green, each through the filters of
`0x5881b0`; events pass always). Only when there is one, and the option
`checkSitrepEveryTurn` (`0x97a060`) is on, does it set the flag `0x958450`.
`0x4516b0` then acts on it once:

* an election that waits for the player's vote opens the foreign office at
  the senate instead ([ui-layouts.md](ui-layouts.md));
* else it presses the SitRep button, except on turn 1 with the Master's
  notes on (`0x4ee230` and game `+10`): then nothing is pressed, the flag is
  cleared all the same, and the note's CLOSE opens nothing either;
* the button (`0x44dd80`) opens the screen, or, while a Master's note is up,
  marks the report as waiting (`0x4ee2a0(1)`): the note's CLOSE opens it
  ([masters-notes.md](masters-notes.md)).

So a turn with nothing to show stays on the map, and no report waits behind
its note. The port does the same (`sitrep::opens`, `Hud::turn_done`). The
lines it adds of its own (`Item::own`: a refused order, a debt) are listed but do not open the screen, since the original
tells none of them. When a turn is played again with orders in its battle
and the news comes or goes with it, the screen follows. After a load a saved
SitRep opens too (`Hud::galaxy_opens`).

**Turn 1 can have news** (2026-12-29). A game is made with the reporter shut, but
it is open again when the galaxy ages once (`0x4c68e0`), before the first
autosave. So turn 1 tells of a leader hired, of empires that start within two
links of each other, and of what a find in the home system set off (a
technology, `SpecialResearch`; a splinter colony of the finder's own people,
`NewColony`); what the Senate's opening and the finds themselves would tell is lost.
The port always worked these out, but until then a new game's first map did not
open the SitRep on them, only its button did (`Hud::opening_news`).

## In the client

`moo3_client::sitrep` writes each report from its row's texts
(`moo3_data::rules::sitrep`), putting the values in for the keys in any
case. A planet shows as its star and number (`Alpha II`), a string id as
its string, a technology by its name, a species by its race name and an
empire by its name. The client picks the text by the turn and the
report's place instead of `rand()`, so a report reads the same each time
the screen is drawn; the reports of a loaded original save keep their own. Green, yellow and red show as such; events show
yellow. Refused orders and a treasury in debt are added by the client
itself.

### "You have pending Diplomacy messages." (8.4)

`PendingMessages` (texts `DIPLO001` to `DIPLO003`, icon
`ICO_SitRep_PendingMessages`) is posted by `0x5be770`, once a turn, when the
local player read any new message (status 8) but the end of trade agreements
(9), the end of treaties (10) or a declaration of war (14), which have
reports of their own. A proposal counts; an answer to the player's own does
not. It is an event, so it is in the blue box, below the red reports, and no
filter hides it. On loading, `0x588430` clears the list and posts the saved
reports again, so it shows once.

The word "Diplomacy" in it is a link, `<H>#<Diplomacy>#Diplomacy<H>`. Its
click (`0x456740`) sets the foreign office's tab to DIPLOMACY, presses the
foreign office's button and closes the SitRep.

## Links

A name in a report is `<H>#<Kind>id#Name<H>`, drawn underlined
(`0x703020`; the line turns black under the pointer, `0x702ef0`) by
`tHyperlinkHandler` (`0x935524`). A click goes by the kind (`0x456740`
and its siblings): one of the player's planets opens the planet's screen,
another's its system with the planet picked; a system picks its star on
the map (with Shift, opens it); a technology opens the technology matrix
with the item picked, an Antaran X the Victory screen; a leader or spy the
Personnel screen (a spy its ESPIONAGE tab, on AGENTS IN THE FIELD); "Diplomacy" the Foreign Office; a bill the ORION SENATE
tab. Each closes the SitRep. The port keeps the links as spans of the text
(`sitrep::Link`) and follows them in `Hud::follow`.

In QA's captures the line takes in the one character after the name: the
stop of "Onnahee VII.", the mark of "Tania III!", the space of "Diplomacy
messages". A bill is a link while it is proposed or seconded; in a failed
bill's or an adopted law's report its name is plain, as is what a queue
built. The port does the same (from the captures; not traced in the exe).

## The port's texts against the original's (plan 8.6)

Every report the sim raises is written from its `ReportType` row's own
`wStrings` texts (`crates/moo3-data/examples/sitrep_ls.rs` prints all 291
rows with their three texts). The client draws one of the three by
chance too (`sitrep::drawn_pick`), from the seed, the turn, its count of dice
and the report's place, so it stays the same after a load. The client's own lines have
no row in the original, which tells none of them:

| Port line | Original |
|---|---|
| "An order was refused: ..." | none (the original refuses orders as they are given) |
| "X is now ours", "X has been lost" (gone since the KLACKON gift of Voross IV) | none; a colony landing is `NewColony`, a planet lost for want of people `LostPlanetPopDown`, a revolt `RevoltPlanetLeft` (all raised by the sim already) |
| "<task force> arrived at X" (gone with them) | none |
| "The treasury is in debt: N AU" | none; `EmpireBankrupt` warns with fewer than 11 turns of money left |
| "Field reached level N" | `TechTheoreticalComplete` (SITRF008); the line is dropped as it told the same thing twice |

The original writes technology, leader and planet names as links (`<H>`
with `0x587410`, `0x587500`, `0x587170`); see Links above.

Lines seen in the original, with their rows, all raised by the port:
population falling `LostPlanetPopDown` (LOSTPL01 to 03), a planet's
defence lost `SBDefendLost` (SBATTL01 to 03), a planet bombarded
`TheyBombarded` (SCTHBMB1), technologies stolen `StealTechT` (StlTch01 to
03) and, for the thief, `StealTechS` (STEAL01 to 03).

Four shipped lines hold a second `\*KEY` (`SPY66`, `SPY70`, `SCIBDRC2`,
`Event069`). The original shows `SPY71`'s text alone, so the string reader
splits them there.

### Telling an alternate from a difference

Two screenshots of the same event may show different texts and both be
right: look the text's row up with `sitrep_ls INSTALL_DIR WORD` first. Only a
text of another row, or of no row, is a difference. Rows the QA of 8.2 met,
read from the install (texts in the order `TextTag`, `TextTag2`, `TextTag3`):

| Report | When | String ids | Told apart by |
|---|---|---|---|
| `SBAttackLost` | our attack on a planet failed | `SBATTL07` to `09` | "front line reports a defeat", "still remains out of our control", "unable to smash the defenses" |
| `SBDefendLost` | our own planet's defence failed | `SBATTL01` to `03` | "terrible defeat", "overwhelmed", "our forces have been destroyed" |
| `SBSystemLost` | a battle over a system, no planet attacked | `SBATTL13` to `15` | "have reported defeat", "resulted in our defeat", "have lost the battle in" |
| `SBDraw` | no winner, a ship lost | `SBATTL19` to `21` | "resulted in a draw", "still raging", "Neither side" |
| `SpyBuilt` | a spy finished training | `NEWSPY01` to `03` | "available for insertion", "ready for work", "ready for an assignment" |

QA's "has been lost and our forces have been destroyed" against our "have suffered a terrible defeat" (kl217, Achird VI,
2027-01-01) are the third and the first text of `SBDefendLost`: one report (posted at `0x469bc5`), one draw (`0x5cc52a`).

A new spy has only these three in the shipped strings, and `0x5cc4c0` draws among all
three alike. The port has all three and goes round them by the turn and the report's
place, so which one shows on a played turn differs by chance (QA, 2026-12-27).

`OurPlanetDefenseless` and `TheirPlanetDefenseless` name one string three
times, so they always read the same.

## Still to report

The senate's members, leaders, the delay box's disbands, and the rest of
the 291. (A battle where no ship has a weapon lasts until its time runs out
and says `SBDraw`, as in the original, since 2026-12-24.)
