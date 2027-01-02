# Saved games: replays, with a state to start from

Status: Accepted (plan 7.1, 2026-12-13; the stored state 2026-12-25).

## Decision

A saved game is the start of the game and every turn's orders
(`moo3_net::SaveGame`, the format plan 4.6 made for network resyncs),
written to a `.moo3save` file. Loading builds the first state from the start
and plays the turns again. Since version 22 a save also holds the state before
its last turn, where this build can read it, and only that turn is played
(["Stored states"](#stored-states)). The orders are still the save: whatever
happens to the stored state, the game loads from them.

## Why

* The simulation is deterministic, so playing the orders again gives the
  exact state. The save never depends on an encoding of the state, which is
  large and still changing with every plan item.
* The state hash after each turn is kept. A save made with another build or
  other rules stops loading at the first turn that comes out different, with
  a message, instead of going on into a wrong game.
* The orders are small: a game of computer empires adds a few bytes a turn.
* The same file can be sent to a network player to resume or repair a game.

## Costs

* Without a stored state, loading takes as long as playing the turns again,
  and that grows faster than the turns do: about 90 seconds for turn 230 of a
  large galaxy with eight computer empires.
* A change to the simulation's rules makes the turns of earlier saves come out
  different. Such a save loads only while the simulation can still play by the
  earlier rule (`moo3_sim::PastRules`, since 2026-12-25): a turn that comes
  out different is tried by each of those, so a game begun in one build and
  carried on in the next loads too. A turn can also come out right by rules it was
  not played by, when they differ only in something the hash leaves out (what
  an empire's leaders do, protocol 134). The next turn then comes out right by none, so the turn before
  it is tried by the other rules as well (`play_two`, since 2026-12-30). The rules go
  back to 40ec0b2 (#553): a new game played on it or later loads. A game begun
  from an original save goes back only to 7d02dc3 (#563), which also changed how
  such a game starts. A game begun from an original save on a build that dropped
  the person's kept taxes and spending (to protocol 34) is started that way again
  (`SaveGame::replay_started`). Before 40ec0b2 a person's tax rates were set at another
  point of the turn, so those saves mostly stop. The builds from 40ec0b2 to
  7d02dc3 all have network protocol 22, so the number does not tell them apart.
* Each earlier rule a turn is tried by costs a whole turn, about 4 s of processor time late in a game. Since 2027-01-01 a save
  tells by which rules its last turn was played: `SaveGame::record` puts how many entries `PastRules::ALL` had into the last 12 bytes of
  `SaveGame::build`, which nothing read, so the layout is as it was. The note holds for that turn alone and proves itself
  (`SaveGame::note`): a damaged one tells nothing, as a turn can come out right by the wrong rules and lead to another state. A later build tries those rules first, then the list as before.
  Older saves tell only their format, which bounds how new the rules can be (`NEWEST` in `save.rs`: 22 up to protocol 90, 23 up to
  144, 24 without a note up to 160). The list is tried from there on to the oldest, and the newer rules after them.
  Rules that cannot play the turn otherwise than some tried already are skipped (`PastRules::in_a_turn`), and the rest
  are tried two at once; the first in that order that fits is taken. In a network game every machine must try the same rules first, so `Joined::build` carries those bytes to the guests.
* A save of a newer build is refused at once where a player waits (`SaveGame::open`, 2027-01-01): a note of more entries than this build has
  (`SaveGame::is_newer`) lets the last turn be played once, by today's rules from the stored state, and no older rule be tried. It
  opens if that fits. `--load` still tries everything (`replay_started`), as a build of a branch may have had more rules than this one and
  lacked others. A newer format or a kind of order not known here gives the same words (`NEWER`).
* The file has a version number. Version 2 (plan 6.8) added the random
  events, the victories and the combat timer to the game's settings;
  version 1 files still load, with those at the settings every earlier
  game was played with (normal events, every victory, five-minute
  combats). The network protocol went to 2 with it.

## Stored states

`SaveGame::stored` (version 22, protocol 44, 2026-12-25) is the state before the
last turn, and how many turns led to it. `GameState::to_snapshot` writes it (MessagePack
with the fields' names, then zlib), 1 to 3 MB late in a game.

* **The state before the last turn**, not after it: a loaded game opens with
  that turn's reports, so the turn is played anyway, and its hash then
  proves the state. The stored state's own hash is compared first.
  A tool that reads the file and stops at this state is a turn behind what the
  player sees.
* **A state that does not fit is passed over**, and every turn is played as before.
  So a change to the state costs players one slow load of each older save,
  and never the save. The save made after it is quick again.
* **There is no version of the state to raise.** What is read is written again and
  must give the same bytes (`GameState::from_snapshot`). A field added, taken
  away or renamed fails that, so do not put `#[serde(default)]` on one: it changes
  nothing here. A new type inside the state derives `Serialize` and
  `Deserialize`; the compiler asks for it.
* **A field with `#[serde(skip)]` is lost** on the way. Only what the game's
  rules files give, or what is empty between turns, may have it.
  `moo3-headless --verify` and `--time` fail when a state does not come back
  equal.
* **A changed rule** needs nothing more than "When a rule changes" says: the
  last turn is tried by the earlier rules too.
* **Saving does not wait for it.** The client writes the save without the state
  at once and a thread puts it in after (`saves::store_later`), if the file is still that
  save. A client that dies in between leaves a whole save that loads slowly.
* **Network games**: `Resync` sends the stored state along, and a host makes one for
  a player who comes back (`Door`), so that they need not play a long game again
  while the others play on. One who has to is waited for: their machine says it is
  there meanwhile (plan 4.14).
* **While a long load runs** the window shows the turn it is at. It is
  open for that with `--load` too.

Not chosen: a state every so many turns (more to write, and turns to play still),
and keeping every earlier layout readable (a second history beside
`PastRules`, for a state that changes most days).

## Orders of a turn not ended

A save made before END TURN also holds the orders given since the last turn
(`SaveGame::waiting`, version 20, 2026-12-25), as END TURN would have sent
them. They are not played on load: they wait again, and the screens show them
as before (`Session::keep`, `Session::view`). The original forgets
them: its save is the game as the turn opened, one byte from that turn's autosave
(seen 2026-12-29, bug 217 of [`original-bugs.md`](../original-bugs.md)).

* `Session::save` makes every save the client writes, and `Session::keep` takes
  every record a game starts from. A record put in `Session::record` by hand
  loses the waiting orders.
* The Technology screen orders its research shares only as it closes. A save
  made while it is open (GAME MENU works over it) holds the orders it would give
  then, and neither the screen nor the game changes (`Hud::orders_on_closing`,
  2027-01-01). Every other screen orders at each click or slider let go.
* In a network game a machine knows its own player's orders only, until
  everyone has committed to theirs. So a save holds the orders of the player who
  made it, and their issuer tells whose game it was: LOAD GAME opens on that
  empire (an older save opens on the first person's, the host's), and RESUME
  GAME seats the host there first.
* RESUME GAME gives the waiting orders to whoever takes that empire. Nobody
  else is sent them (`SaveGame::for_empire`). The other players give their orders
  for that turn again, unless they load their own save alone.
* A player who comes back into a running game (`Door`) gets the turns played; the
  orders they had not sent are gone with their client.
* Two players' saves of one game (2026-12-26): with nothing ordered yet and the same
  notes seen, they differ in one byte, the issuer of the waiting orders, which is
  the player's own empire. It comes after the turns, so its offset grows with the game.
  Once a player has dropped and come back there is a second, near the start: their
  client number in `StartGame::people`. The host gives each connection a new number and
  sends it to the one who comes back; the others keep the first. Nothing reads it
  after the start but a new host, which numbers everyone again (`net::renumber`), as
  RESUME GAME does (`net::reseat`). It is not in the state or its hash.
* When the host is lost in the middle of a turn, the game goes on alone from
  before that turn with its orders waiting (`Session::not_played`), so it can
  be saved whole.

## Network addresses

A save lists a network game's people, but not where they played from:
`Session::save` clears their addresses, so a save can be passed on. RESUME GAME puts in
those the players come from then. Saves written before 2026-12-25 still hold them until
saved again.

Since version 23 (protocol 91, 2026-12-29) a save has the network game's name (`StartGame::game`), as the
original's header does. RESUME GAME fills it in; an older or single-player save has none.

## The game's version

A game is played by the original's rules or by version 1.3 (`moo3_sim::Edition`, since version 24 and protocol 145,
2026-12-31, plan row 10.0). The player picks it on the main menu for the games begun from then on, and the pick is remembered
(`gameVersion` in `Settings.ini`). The save has it in the settings (`Settings::edition`), so a game keeps the version it was
begun with, whatever the menu says later; in a network game all play the host's, and a resumed one keeps its save's.

* A save of before is the original's, and so is a game begun from one of the original's own saves.
* `GameState::edition` is neither hashed nor written into a stored state while it is the original's. So nothing about older
  saves changed: their hashes and stored states are the same byte for byte. In a 1.3 game it is in both.
* **A rule of 1.3** (plan section 10) asks `state.edition`, or `config.edition` while the galaxy is made, and leaves the
  original's way as it is, dice too: `if self.edition.is_original() { ... } else { ... }`. What it adds to the
  state must stay out of the hash and the stored state while the game is the original's, as the edition does.
* It is not a `PastRules` entry: those are for faults of earlier builds of the port. But once players can have 1.3 saves, a
  change to what 1.3 does breaks them as any changed rule does, and needs a new protocol and a past rule, asked together with the
  edition. `PastRules::laws_do_nothing` is the first (protocol 147): `GameState::laws_act` asks both.
  `PastRules::tribute_adds_up` is the second (protocol 148). A 1.3 rule that only an order new to it brings up needs none, as no
  earlier save holds that order: the intensity of a ground battle (`Command::GroundIntensity`, protocol 151).
* `rules-147-v13.moo3save` is the first kept save of a 1.3 game, with six laws of the senate in force. `-- --ignored` writes such a
  one beside each new `rules-N.moo3save`, and the test that plays the newest byte for byte plays both. A 1.3 rule that this small game
  never meets should be put into it (`first_by` in `tests/saves.rs`, asking for 1.3), which changes what the kept 1.3 saves
  before it start from: give those their old start. So the kept 1.3 game is called "Kept with tribute" since protocol 148, and only
  a game of that name begins with tribute.
  Since protocol 149 (`PastRules::called_off_counts_as_lost`, the third) it is called "Kept with tribute and no combat", and begins
  with a planet won beside a battle called off as well.
  Since protocol 151 it is called "Kept with tribute, no combat and a landing", and has a ground battle on its first turn too.
  Since protocol 152 (`PastRules::ground_picks_do_nothing`, the fourth) it is called "Kept with tribute, no combat, a landing and picks":
  its race has a ground combat pick, and infantry is raised on the first turn.
  Since protocol 153 (`PastRules::expeditions_may_start_at_zero`, the fifth) it is called "Kept with tribute, no combat, a landing, picks
  and an expedition": a task force is sent from a black hole on the first turn.
  Since protocol 155 (`PastRules::breakaways_lack_effects`, the sixth) it is called "Kept with tribute, no combat, a landing, picks,
  an expedition and a breakaway": a planet breaks away on the first turn, from an empire that knows a technology with an effect.
  Since protocol 156 (`PastRules::force_cuts_overshoot`, the seventh) it is called "Kept with tribute, no combat, a landing, picks,
  an expedition, a breakaway and a shortfall": a computer empire with six carriers is too deep in debt on the first turn to pay for all.
  Since protocol 158 (`PastRules::full_areas_idle`) it is called "Kept with tribute, no combat, a landing, picks,
  an expedition, a breakaway, a shortfall and full areas": every area of one homeworld holds all its empire knows. This
  rule was the port's own in both versions until protocol 149 (`PastRules::full_areas_add_worth`), so `GameState::full_areas_count` asks both fields.
  Since protocol 159 (`PastRules::trades_unweighed`) it is called "Kept with tribute, no combat, a landing, picks,
  an expedition, a breakaway, a shortfall, full areas and a demand": on the first turn an empire reads a demand for more than a quarter
  of its gross product, from one it gets on with.
  Since protocol 161 (`PastRules::spies_fall_short`) it is called "Kept with tribute, no combat, a landing, picks, an expedition, a breakaway, a shortfall, full areas, a demand and spies":
  a mission frightens one empire's people, another ends in a scandal that names the spy's owner, and a recruit in training remembers
  what was paid (`Recruit::paid`, stored and hashed only when known).
  Since protocol 163 (`PastRules::planets_sold_cheaply`) it is called "Kept with tribute, no combat, a landing, picks, an expedition, a breakaway, a shortfall, full areas, a demand, spies and a planet's price":
  an empire reads a close friend's offer of three fifths of what one of its planets is worth.
  Protocol 166 (`PastRules::planets_never_recover`) needed no new start: empires are settled over in the kept game as it was.
  Since protocol 167 (`PastRules::weapons_anger_nobody`) a side of its ground battle that draws nuclear weapons is minded for them; the
  game needed nothing new for that and keeps its name.
  Since protocol 168 (`PastRules::silent_without_counter`) the name ends in "spies, a planet's price and a refusal": an empire reads a
  pact, wants something besides and finds nothing to ask for. In this game alone the reply roll to a pact always says so.
  Since protocol 169 (`PastRules::sanctions_spare_trade`) the name ends in "a planet's price, a refusal and an embargo": an empire has
  raised its sanctions on another to an embargo.
  Protocol 171 (`PastRules::fires_on_ticks`) changes space battles alone, which the kept game has none of. The test
  `games_of_1_3_with_battles_by_earlier_rules_load` stands in for it: it has the hashes that a 1.3 game full of battles came to by the build
  before. A later 1.3 rule for space battles should add today's hashes there first, as its own "before".
  Protocol 174 (`PastRules::battles_weighed_wrongly`) did so.
  Since protocol 172 (`PastRules::gifts_moved_unasked`) the name ends in "a refusal, an embargo and a gift": a computer empire
  reads a gift and says yes, which the giver hears.
  Protocol 175 (`PastRules::counts_repeat`) needed no new start: every game's powers change with it, the first state's too.
  Protocol 176 (`PastRules::settlers_miscounted`) has `a_game_of_1_3_with_settlers_miscounted_loads`: nobody in the kept game lists a planet.
* `--rules 1.3` starts such a game with `moo3-client` (a game started at once, or `--host`) and `moo3-headless`.

## When a rule changes

`crates/moo3-net/tests/saves/` keeps a save written by each build's rules,
`rules-N.moo3save` for network protocol N (`rules-22-40ec0b2.moo3save` is from
an earlier build with the same number). `crates/moo3-net/tests/saves.rs`
loads them all, and checks that today's build plays and writes the newest one
byte for byte. When it fails after a change you meant to make:

1. Raise `PROTOCOL` (`crates/moo3-net/src/lib.rs`). The handshake's build id
   names only the crate's version, which has never changed, so this number is all
   that keeps two builds with different rules from playing together. Raise
   `VERSION` (`save.rs`) as well when the bytes of a save changed.
   A number raised for the network's messages alone needs the kept save of step 3 as well, and nothing of step 2.
2. Keep the rule as it was behind a new field of `PastRules`, and put it first in
   `PastRules::ALL`. An entry there is a whole build's rules: the entries of
   older builds need the new field set too. Not needed when every order an
   earlier build's screens could give still plays the same, as with protocol 24
   (orders to a task force formed the same turn).
   A field that only games of one version ask, or only the making of a first state, also goes into `PastRules::in_a_turn`:
   without it older saves open more slowly, and nothing else. Exactly one entry for each changed rule: saves count them.
   The old rule must be whole: a step added to the turn for the new one alone may
   not draw dice under the old (the hash counts the draws), as #798's did.
3. `cargo test -p moo3-net --test saves -- --ignored` writes the new
   `rules-N.moo3save`, and the new rules' lines in `past-battles.txt` and `past-ruins.txt` (below). Never
   write over a kept one: it stands for saves players have.
   A rule that changes something the hash leaves out can pass every test here and still stop
   older saves a turn later: load saves of the build before, of games played from their start, as well.
4. When the earlier rule cannot be kept, delete the saves it breaks and say here
   which builds' saves stop loading.
5. Before the merge, load the older saves kept on cthis's PC (never in the repository) with the new code:
   `bash C:/Users/c_thi/MOO3_RE/saves134/check.sh WORKTREE go` loads 247 saves, all of the original's rules, and with `go13` 77 of
   version 1.3, by builds of protocol 145 to 160 (single games, network games, turns 1 to 351). **A rule that only 1.3 asks is checked by
   `go13` alone.** `go13.tsv` there says where each came from and what it must give; the copies are in `go13/`. A time-out is not a refusal:
   the old saves can take minutes each.

The kept saves' game has no space battle, so `past-battles.txt` beside them keeps what
a game full of battles comes to by every build's rules, one line of hashes for each entry of
`PastRules::ALL` and one for today's, the oldest first. Each line was written by the build it
stands for (the first 62 by 0847e87e), and `battles_of_every_earlier_build_load` plays them all.
`past-ruins.txt` does the same for a game where buildings and areas are destroyed every turn (the first 74 lines by
366b56f0). A rule that puts something new in the state is switched off where that is made: cleared away later in the turn,
it is still seen by the steps an older rule has in between, as #823's ruins were.

How a game begins goes by the past rules too, down to the first orders of the player's own AI:
`GameState::with_empires_by` and `from_original_by` set `GameState::past` for that, and
`SaveGame::replay_started` tries every build's start with that build's rules. A new rule needs no
line of its own there.

The test's game is small and on made-up rules: a rule it never uses can still
change unseen, so a change to the turn's rules raises `PROTOCOL` even if the
test passes.

## Where

* `moo3_client::saves`: the folder (`MOO3_SAVE_DIR`, else `MOO3/Saves` in
  the user's application data), file names, listing, and the SAVE GAME and
  LOAD GAME panels.
* Each turn is saved by itself in `AutoSaveHistory` in that folder, the
  last five kept (`saves::autosave`,
  [`save-files.md`](../reverse-engineering/save-files.md)).
* The window's GAME MENU: Save Game and Load Game. `moo3-client --load NAME`
  opens a save by its name or path.
* `moo3-headless --save FILE` and `--load FILE`: a run can be saved and
  carried on, and it ends with the same hash as one straight run.
* Network games are saved the same way: every machine gets each turn's
  orders from the host (`TurnOrders`), so any player can save
  (`moo3_net::host_turn_played`, `client_turn_played`). RESUME GAME on
  the MULTI-PLAYER SETUP screen hosts a save again: it needs as many
  players as the save had, who take its people's empires in the order
  they join (the host first), and each is sent the save (`Resync`) to
  play again and check.
