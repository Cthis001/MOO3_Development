# Handoff: section 9 discovery, star lanes, loaded saves and blockades, 2026-12-23

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoff before (the
lost-assault and new-spy SitRep lines) is `git show d31be87:handoff.md`.

Main's own threads since PR 488 are merged into this branch (up to PR 507). What
they left still stands: `git show 01429de:handoff.md` (the second QA copy), `git show 345925b:handoff.md` (Planets list figures and
gifts, row 9.65), `git show e79e711:handoff.md` (military grants and colony ships),
`git show 0cf7f1a:handoff.md` (the senate over turns), `git show 1beb248:handoff.md`
(SitRep links; dismissing a leader is done here), `git show 3d571bc:handoff.md` (Finance ledger), `git show 65d445e:handoff.md`, `git show 201aa30:handoff.md`,
`git show 8a1ec29:handoff.md`, `git show 6dbbf4b:handoff.md` (PRs 495 to 499),
`git show 765adaf:handoff.md` (diplomacy messages),
`git show 17d3fdc:handoff.md` (SHIP TASK FORCE screen),
`git show 47c2699:handoff.md` (Antaran portrait), `git show dcc64b0:handoff.md`
(staged invasion) and the "Not done" list in `git show 5a93319:handoff.md`. The
merges made this branch's network protocol 18, its save version 16, its `KeepPosts`
order 106 and its `DismissLeader` order 123.

## What this thread did

Branch `claude/project-thread-lky2vw`. PR 488 is merged; the work after it
(from 9.52 on) goes in with this file, in one PR.

* Compared the original with the port from row 9.2 on. Plan:
  [`docs/plans/9-discovery.md`](docs/plans/9-discovery.md); evidence:
  [`docs/parity/verification-9.md`](docs/parity/verification-9.md).
* Fixed what cthis asked for: computer fleets keep to the star lanes (9.63).
* Fixed what a loaded original save lost (9.62, 9.64) and the save tests (9.55).
* Built blockades (9.2), the power ranking and spy risk (9.35, 9.11), the planet
  governor's goals, shipyard hull limits and the computer's ship orders (9.3).
* 9.4: one reserve of ships for a whole empire, scouts and colony ships formed
  from it, task forces filled as the original's, no way through another
  empire's system without a treaty, defence that holds nothing back, attacks on
  shared systems first. Original saves now bring the Guardian, the Antaran
  expeditions and the artifacts.
* 9.60 and 9.47: computers attack from orbit only a planet they have just won;
  struck planets keep their last people for a few turns; missing sound names.
* 9.51, 9.52 and 9.72: a message's lists are rolled as it is made; garrison
  lists last from turn to turn; a planet is claimed only once a whole unit of
  people lives there.
* 9.10: more turn reports. 9.45: the general search's six questions answered;
  computers may declare war on the New Orions late in a game, labourers are lost
  at the end of the turn, bombardment and ground battles count as war losses.
* 9.46: GameSpy is gone from the port; internet play through Discord or Steam is
  designed in [`docs/design/internet-play.md`](docs/design/internet-play.md) and
  waits for cthis's choice.
* 9.53: `moo3-headless --no-space-combat` and `--no-ground-combat`.

* 9.6: region buildings raise how many people a region holds and its ecosystem,
  abandoned planets' people can starve, migrants avoid struck planets. 9.72: a
  computer sends one system colony ship to a planet, not one after another.
* 9.36: computers redesign on the original's turns and drop the old designs
  nothing uses; fleets on their way stop only for ships, not planets, and not
  under a treaty; settlers left without pods stay as a garrison.
* 9.72: computers send no colony ship into a system another empire holds with
  system ships, unless they are full allies; as many go out as in the original.
* 9.70: late turns take less than half the time, with the same results.
* 9.43: the map's lanes, wormholes and dust are the original's, and move with the
  graphic detail. The sine and cosine tables were swapped: new galaxies' arms now
  wind the right way, so the port's games from one seed differ from before.
* 9.71: stars, star names and nebulae have the original's sizes and light, and the
  nebulae shine over the stars.
* 9.43: the department frames slide open and shut at the UI animation speed
  (`moo3_client::slide`).
* 9.38: the spreadsheets nobody reads are no gap.
* 9.17: an invader has to win every region of a planet, empty ones too; a
  conquered planet settles down; militia and units by the right region and
  species (`Region::holder`).
* 9.34: the New Orions' punishment mark loads from original saves; `--slot N`
  picks the person of a LAN save.
* 9.66: Multi-player Setup's "Room code" plays through a relay (`moo3-relay`);
  a new host opens the same room again.
* 9.33 and 4.12: the original's waiting screen (names red, then green) and lost
  connection box; a new host lets players back in; a player left a turn behind
  catches up; RESUME GAME lists the original's saves too.
* 9.22: the original's keys and its hot key list (`?`); Enter and Space no
  longer end the turn, Shift+Enter does. 9.21: the pop-up help boxes.
* 9.49: an outpost leaves its planet unowned; only its region is the empire's.
* 9.37: the map shows the foreign fleets the empire's scan reaches
  (`scene::seen_task_forces`, `moo3_sim::sight`), and outposts explore and watch
  their star. The original's AI and orders look at fog in few places, all ported.
* 9.54: the game decodes Bink itself (`moo3_data::bink`); FFmpeg is not used any
  more. A slow start no longer eats a short movie.
* 9.19: ambassadors talk as a message is viewed (`clips.rs`, `Mixer::talk`). Not
  heard or watched beside the original yet.
* 9.28: the game's own mouse cursors, and the galaxy map scrolls at the window's
  edge (`cursors.rs`). Try both in the window; screenshots cannot show them.
* 9.59: every text's spaces are as narrow as the original's (`Spacing`), and long
  texts break where the original's do (`screen::broken`).
* 9.27 and `b` of 9.22: the map zooms only as far as the original's (1 to 6 pixels
  a parsec), `b` shows the empires' borders (flags, frames, coloured lanes), and
  the open department panel is joined to its tab.
* 9.57: the FOREIGN MATRIX works (`foreign_matrix.rs`): Select Empire, Show Empires
  That, flags, and the box on what two empires have with each other.
* 9.31: the PERSONNEL screen shows hired leaders and lets them be dismissed; its spy
  lists are the original's, and their orders can be taken back (`Session::withdraw`).
  Black headings keep their height and centred words run past both edges, everywhere.
* 9.20: after the ending movie the end game screen (`end_game.rs`) shows the
  statistics, the other empires and the HISTORY graph. A fallen empire is told the
  original's reason, which changes the state hash of games where a capital is conquered.
  Computer empires are named from their race's lists: setups leave their names empty.
  Race Picks from GAME MENU only shows the picks, as the original's does.
* 9.26: the star system screen looks as the original's (planets with their saved
  surfaces and clouds, moons, moving sun, markers, star RENAME, both SURVEY panels).
  The audit's `StarSystemScreen_New` and `_Original` pictures have swapped names, so
  7.14 had made its words light by mistake. The top bar shortens its amounts and
  shows next turn's research. Loaded saves keep the research points agreements brought.
* The Technology screen's schools show the levels an original save holds (Energy
  showed 1 for 18).
* 9.32: the Technology screen as the original's (green sliders, pictured research
  items, VIEW BY, school descriptions, project events, scrolling), and development
  plans saved and loaded (`dev_plans.rs`, `saves::Panel::open_plans`).
* 9.30: the encyclopedia looks as the original's and has its keyword search and See
  Also links (`encyclopedia.rs`); the multi-player lists use the original's rows
  (`Setup::rows`); every screen asks for its Master's note.
* 9.61: the GROUND COMBAT PHASE page follows the bombardment phase (`invasion.rs`). A
  battle's plan and weapons are asked for there; the window before the turn is gone.
* 9.16: the planet turns and burns under attack (`siege_globe.rs`), numbers fall and
  sounds play (`Mixer::play_scene`); nobody has listened to them. The ground battle
  window's lists are the original's. 9.23 had nothing left to build.
* 9.15: lost ships tumble, explode and break up (`wrecks.rs`), missiles, the Guardian
  and the New Orions have their own models, battle sounds fall off with distance and
  are limited (`battle_view::Crowd`). Nobody has listened to them.
* 9.25: SCRAP ITEM only marks a build item that has points in it, until the turn ends,
  and UNSCRAP ITEM takes the mark off (`Command::ScrapBuild`, tag 124).
* 9.7: single buildings can be pulled down and queued improvements taken back from
  the planet screen; queues drop what has no place; terraforming suits the most
  numerous people; planets keep their first leader; each orbital belongs to its
  planet (`fleet::Ship::orbit`); CUSTOMIZE's mineral and biodiversity picks work.
* 9.39: the 377 small rule functions have verdicts. They led to military grants
  (`moo3_sim::military_grants`), which buy build points for the planets'
  military queues. PR 505 ported them too; the merge kept one, with what each had
  right (the allowance is all a planet absorbs, bug 128; planets in the order gained).
* 9.41: the 50 same-data functions are read; nothing is missing now 9.15 is in.
* 9.40: the 541 small functions of the QA areas are read; no gap.
* 9.42: the 2,267 unclassified functions are linked to the code that uses them
  ([`docs/parity/function-links.tsv`](docs/parity/function-links.tsv)); no gap.

## What is next

9.14 (starbases and doom stars in battle), what is left of 9.22 (turning and
tilting the map) and of 9.4 (its plan row lists it), then the other open rows of
section 9. Start from main on a fresh branch. The Verify rows are done. 4.12 needs another two-PC LAN run.

## How to measure again

The probes are in `C:\Users\c_thi\MOO3_RE\disc9\probe` (outside the repo; their
paths point at this thread's worktree, so change `Cargo.toml` if it is gone).
`census START TURNS` compares totals after a long run (set `NOEXPL=1`: the port
now loads exploration itself), `offroad START TURNS` counts legs, `turn` and
`sit` compare single turns, `mig1` people by kind of planet, `mig4` which empty
planets get settled, `ori` one homeworld region by region, `tf15 STAR` its fleets, `blkturn FROM TO` blockades. `born START TURNS` counts
new task forces, `war START TURNS` planets lost and taken, `mask SAVE...` which task forces each
empire sees against the save's own marks, `strike TURN...` the New
Orions' punishments, `def FROM TO` lists them turn by turn beside the original's. The save tests want
`MOO3_COMPARE_DIR=C:\Users\c_thi\MOO3_RE\savegames_backup`.

## Leads

* Played on for 35 turns from turn 65, the port loses 6 planets where the
  original loses 3; the other three only just survive there (9.69). `life`
  undercounts the original's task forces, whose names repeat: use `hold`.
* The strike of turn 46 is weaker than the original's (its force is drawn).
* `AgeGalaxy` (about 160 ms late in a game) is now the slowest late phase;
  battles were made much faster with the same results.
* Three empire turns pay 1 or 2 credits too much or too little upkeep.

## For the next QA

* The other open rows of section 9, and all its Screen and Assets rows, which
  need both games on the desktop.
* 9.12, 9.13 and 9.29 wait for cthis's battle play-through (8.1).
* Before logging a SitRep wording gap, run `cargo run -p moo3-data --example
  sitrep_ls -- INSTALL_DIR WORD` with a word of each line. Same row: no gap.
* The original's pick cannot be matched, so one run never shows all three.
