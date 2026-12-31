# Loading the original's saves (plan 7.5)

cthis chose the full import: the port loads one of the original's
`.gam` saves and play goes on from it. This page is the plan. The
layouts found so far are in
[`../reverse-engineering/save-files.md`](../reverse-engineering/save-files.md).

## Why it goes in stages

The original writes every object field by field. There are no lengths
and no field names. A reader that is one byte out reads everything
after it wrong. So each section is read whole, and the check is
exact: the reader has to end on the section's last byte, in every
sample save. That check is strong enough to prove a layout. Each stage
also says what the fields mean where the port needs them.

The samples are the original's own saves. They are kept in the
install's `SaveGameFiles` folder, outside the repository:

* turns 1, 5 and 10 of a Human game against eight computer players;
* the autosaves of turns 6 to 10.

The tests read every `.gam` they find there. A stage that meets a new
kind of object in a new save gets that object added.

## Stages

1. **The small sections** (done here). These are 12 sections:
   * the game state, species and power ratings;
   * foreign relations, with their diplomatic messages, deals and
     leaders;
   * the senate and its laws, the leader history and the Antarans;
   * random events and their effects;
   * the data kept outside the hash, the host's data and the situation
     report.

   `moo3_data::gam::Save::small_sections` reads them.
2. **Technology** (`TECHNOSV`, about 420 KB, done). The game's 516
   technology applications, then each empire slot's research: six
   areas, six fields of study with their levels and points, and the
   applications researched or under way. `Save::technology` reads it.
3. **The galaxy** (`GALAXYSV`, about 500 KB, done). The map's
   settings, then every star with its lanes and planets. Each planet
   has its regions, economic activities, specials, what each empire
   knows of it, its colony and its moons. `Save::galaxy` reads it.
4. **The players** (`PLAYERSV`, about 670 KB, done). Each empire and
   its units: the empire record, sectors and systems as political units,
   ships, designs, task forces, groups, leaders, spies and the AI's
   memory. `Save::players` reads it.
5. **Building the game.** A `GameState` is made from what the stages
   read (`moo3_sim::original`). The original's ids and objects map to
   the port's. The port's own fields that the original has no
   counterpart for get the values a new game would give them. It goes
   in parts:
   * **5a, the map** (done). Stars in the save's order (their ids),
     positions and heights, kinds, names and classes; lanes, off-road
     links and wormholes; each star's planets and moons with their
     bodies and regions (terrain, ecosystem, unrest, buildings and
     economic areas). `original::galaxy` builds it.
   * **5b, the empires** (done). The New Orions and every player, in
     slot order: name, flag, colour, race, whether a person plays it,
     capital, government, treasury, taxes, budget, research points, war
     footing, spending policy and oppression; which planets each holds,
     with its people in each region. `original::empires` builds them.
     Natives come in too, on owned planets and on planets nobody owns:
     a region whose people are a native species (8 to 18, race 0) keeps
     them as its `people`.
     The guardian (slot 32) is left out: the port has no such empire.
     Colonies' own figures (tax rate, queues) come with 5d.
   * **5c, ships** (done). `original::fleets` reads each design as a
     `.shp` file, then the ships: system ships at their star, free star
     ships at the capital (the save does not say where), and task forces
     with their rings, name, mission, size, place on the map, route and
     settling target. The guardian's ships are left out with it.
   * **5d, research** (done). `original::research` gives each empire
     its schools, fields, tech tree and projects, and works out again
     what its known technologies give it.
   * **5e, a game that plays on** (done). `GameState::from_original`
     puts the parts together, with the turn (the original counts from
     1), the senate's seats, which empires have met, and a seed made
     from the save's three random seeds. Two builds of a save hash the
     same, and turns run.
   * **5f, colonies** (done). Each colony's tax rate, money, spending
     shares, research points bought, buildings and its three queues.
     A queue entry's id is a ship design (type 1), an economy area
     (type 2, its kind's code) or a technology's tag: a ground unit
     type's (`Infantry`) or a building's, placed by the entry's sixth
     number (pass 130; before, only ships were read). Each colony's last
     ledger loads too (pass 133): the colony's figures from `+0x08` are
     the planet ledger's in offset order (seven figures, eight words the
     port keeps elsewhere, industry at `+0x60`, the AU value at `+0x68`,
     then fourteen figures), and the gross product is the planet's
     political unit's `+0x34`. The advisers read them when the first
     turn opens; before, they saw zeros. The intelligence budget (budget item 8) is read too
     (pass 129). Spies load too (#361, `original::spies`): each office's
     spies by place, its training line and the risk it sets on each
     empire; the office's edge is worked out again each turn.
   * **5g, relations** (pass 127). `original::relations` fills each
     relation `establish` makes with the save's figures: stance,
     contact, relation and its base, the war and peace counts, the
     declaration of war, peace, treaty, pronouncements and trade
     agreements in force, and each side's casus belli, reactions,
     proposal counters, border policy, war score and messages. What a
     message gives, asks for or counters with is read since network
     protocol 130; until then a planet given the turn before the save
     never changed hands. Loading
     a game clears the declared-war flags, as the original's loader
     does. The military's record of the stance it last saw is read from its
     `+0x1f0` table (by slot, -1 for none). It was taken to be today's stance
     until network protocol 45, so a war that had just lapsed, or a treaty just
     made, never started the border policy over.
     Before this, every computer empire's war footing fell to 1 on the
     first turn (the New Orions' from 4), since every border policy was
     the new record's defensive front.
   * **5h, leaders** (pass 128). `original::leaders` gives each empire
     its ruler (the empire's own leader, `+0x20`, a `tLeaderMain`: its
     five names, `PersType`, `PersNature` and `PersPriority` rows, style,
     ability, luck, persuasion, ambition and loyalty), its plain leader
     (`+0x238`) and its entourage (`+0x23c`). A saved entourage leader
     names its row by the description's string id (`+0x38`, such as
     `LEADDE60`, column 1 of `EntourageLeaderListb`). The leader history
     (`LDRHSTSV`) keeps who has ever hired each entourage leader, a bit
     for each slot, which become the port's bits for each empire. Before
     this a loaded game rolled a new ruler and deputy on its first turn
     and had no entourage.

   A loaded economy grows faster than the original's: from the turn 1
   sample the treasuries grow about 130 AU a turn where the original's
   grow about 35. A new game of the port grows as fast, so the gap is
   in the port's economy, not the import. The autosaves 6 to 10 are
   one game's turns in a row, so a loaded autosave's next turn can be
   compared with the next autosave to find it.

   Found so far (pass 121): the port never paid the grants to planets
   (budget item 0), which every empire pays. With them paid, the
   person's treasury from autosave 6 runs 341, 355, 373, 398 against the
   original's 356, 371, 386, 400. The computers' taxes still climb far
   faster than the original's (one goes from 225 to 647 in four turns
   where the original's stays near 240). Part of that was the
   difficulty: a loaded save played at the rules' difficulty (the
   port's default is Hard, whose `DifficultyModifiers` give computers
   +2 farm and mine and +8 factory efficiency) instead of the save's,
   the header's fifth setting, which is the lowest in every sample. It
   is the save's now. One empire's farms and mines then tripled on its
   second turn: the port let every empire open the Antaran technologies
   by itself (`AntarX05` gives +2 farm and mine capacity), which only an
   artifact does in the original. Fixed. The capitals' output is now
   steady but below the original's (one computer's farms, mines and
   factories make 16, 15 and 51 against the original's 21, 24 and 73).
   Pass 122 ported what government areas do, which the port had left
   out: each region's infrastructure (region `+0x40`, read from the
   save) multiplies every area's efficiency, 1.13 on the person's
   capital. The person's capital now makes 23, 32 and 83 of farm, mine
   and factory output against the original's 20, 29 and 96, and 21
   research against 26. Pass 123 added the original's colony factor
   (planet slot 136: fewer jobs than people works the areas harder);
   one computer capital's farms and research now come within 4% of the
   original's. Pass 124 gave premade races their default ability picks
   and moved growth after the economy: two computer capitals' farms,
   factories and research now come within 1% of the original's. Mines
   were 8% low until pass 125 ported the moons' bonus (a richer moon adds
   `MineEff` to its planet); one computer capital's mines now come
   within 0.2%. Pass 126 turned to the treasuries. The New Orions gained
   2,036 AU more than the original's in a turn: the port charged no
   military maintenance (budget item 9, read from the save now), and a
   loaded game began with last turn's taxes at 0 (`+0x30`, read now), so
   the sliders shared out too little. With both, the gap is 130 AU. What
   is left there comes from the computer AI's war footing and planet
   budgets, which already differ on the next turn.

   Saves in the port are replays: the start and each turn's orders. A
   game loaded from the original has no such start. Building the state
   from a `.gam` is deterministic, so its save's start can be the
   `.gam` itself: its bytes kept in the save, then the turns' orders.
   That needs no encoder for the whole state.
6. **In the client** (done). LOAD GAME lists the original's saves from
   the install's `SaveGameFiles` (and its autosaves) after the port's,
   with their turns; it never deletes them. Loading one goes on from it
   (`--load` takes a `.gam` path too). Its record (save version 4) holds
   the `.gam`'s bytes as its start, so saving and loading it plays the
   turns again from there. Hosting such a game over the network is not
   done yet: network starts have no room for the original's bytes.

**Checked against the original's screens (QA v13, 2026-12-19).** A
turn-1 save (`HUMAN  Turn 0001.gam`, whose turn-1 screens are in
`MOO3_RE/observed/screens`) now loads as the original shows it:

* The person's starting task forces. The original forms them
  (`StartingTaskForces`: a Colony Task Force and two Scout Task Forces)
  in the military's turn step on turn 1 (`tAIMilitary_v9`, `0x6242e0`,
  for an empire a person plays, `0x6383b0`), after the turn-1 save is
  written, so the save keeps those ships free. Loading a turn-1 save
  forms them (`GameState::open_turn_forming`). The three system ships
  (`Hawk Defense`) stay out of task forces; the original's fleet list
  shows them under the home system's name.
* The military maintenance the finance adviser plans with is the units'
  cost as the turn found them (`kept_unit_upkeep`), before the starting
  task forces form: 1 AU, as the original's ledger shows.
* The ledger's Orion Senate trade is the save's (`+0x338`, the empire's
  `field_328[4]`), already in the treasury. Before, the top bar's
  estimate left it out (+16 against the original's +40; now +41).

**QA's own saves (v13, the LAN game's turns 1 and 2, 2026-12-19).** The
save QA loaded is a LAN game's (header version 2): two people, slot 1
(the Windows host, home Ungal, 6 planets) and slot 2 (the Linux PC,
home Herlen, Herlen I to VIII). The original on the Linux PC showed
slot 2's empire; the port's `--load` takes the first person, slot 1.
Both people's figures load as the save has them. Checked there:

* The senate's bills now load (`original::senate_bills`). The saved
  senate holds the bills before it (`+0x18`, which the reader had called
  the laws) and then the laws in force (`+0x24`); each item names its
  bill by id at `+0x10` (`SenLaw21`, written back to front), its proposer
  and seconder slots, stage, votes and turns. The turn-2 save holds
  "Ban on Biological Weapons" waiting for a second, as the original's
  turn-2 report says; before, the port loaded no bills. Which law the
  senate puts forward on turn 2 is a random draw, and the port's draw
  differs (it puts forward Senate Mining Subsidies).
* The top bar's food and minerals are `made / needed`, each planet's
  figure rounded (`0x6f3b50`) before they are summed, red when short
  (`0x450220`): food 25 / 6 on this save, as the original's 25 (the
  port truncated to 24).
* The starting task forces formed on load match the turn-2 save's
  three (Colony Task Force, two Scout Task Forces); the three system
  ships are the Fleets screen's system line, named after the system.
* Treasury estimate: +36, as the original's (+38 when this was first
  written, on 2026-12-16), with the budget items of the original's next save.

`cargo run --release -p moo3-client --example gam_dump -- SAVE.gam`
prints what the port makes of a save beside the save's own fields
(`--all` every empire, `--turn` one turn on, `--stars` every star,
`--header` the header, game numbers and the senate's raw items).

Nothing is known to be missing (plan 9.34): the relations' war losses and
modifier logs, and the header's turn limit, make no difference after a load
([`save-files.md`](../reverse-engineering/save-files.md), the header). A LAN
save opens on the first person's empire, or another with `--slot N`.

Each stage is its own PR or several. Each is proved on the samples
before the next starts. Stage 5 is checked by loading a sample, then
comparing what the port shows with the original's own screens for that
save:
* each empire's treasury, taxes and planets;
* the turn;
* the map.
