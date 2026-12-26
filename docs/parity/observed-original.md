# What the running original does (plan 7.4)

Facts read off the original game (GOG v1.2.5) while it ran, for the port to
match. They come from playing it, not from the code, so each says how it was
seen. Screenshots and the saves stay outside the repository.

How it was run: the GOG install, in a window through dgVoodoo2 2.87.6
(`DDraw.dll`, `D3DImm.dll` and `dgVoodoo.conf` with `FullScreenMode =
false` in the game folder). Full screen, the game drops to the desktop
whenever another program takes the input, so it cannot be driven from
outside. 800x600, captured from the window at its own size.

## New game screen (`START NEW GAME`)

Defaults on a fresh install, and the limits of each spin box (found by
clicking past both ends):

| Setting | Default | Range |
|---|---|---|
| Random event frequency | Normal | |
| Number of computer players | 8 | 1 to 16 |
| Minutes per game turn | 10, "Unlimited" ticked | 1 to 20 |
| Minutes per space combat | 10 | 1 to 10 |
| Combats allowed per turn | 5, "Unlimited Combats" ticked | 0 to 10 |
| Game difficulty | Easy | |
| Galaxy type | 2 Arm Galaxy, Large | |
| Star lanes | Short Star Lanes, Few | |
| Specials | Fewer | |
| Victory | Senate and the five X's ticked; "Become the sole superpower" has no box | |
| Auto-run to turn | 0 | |

This settles two "Not confirmed" items in `docs/rules/manual-vs-game.md`:
1 to 16 computer players (the manual says 1 to 15), and turns of 1 to 20
minutes.

## Turns

* The game opens on **TURN 1**, before any turn is played; ending it gives
  TURN 2. Its saves count the same way: the autosave at the start is
  `AutoSave_00001`, listed as turn 1. The port counts turns played from 0,
  so it shows the turn plus 1 (`main_screen::shown_turn`).
* The SITREP's header reads `GALACTIC CYCLE 3.0` on turn 2, `7.5` on turn 5
  and `15.0` on turn 10: 1.5 cycles a turn.
* The SAVE GAME panel offers `HUMAN  Turn 0001`: the empire's name in
  capitals, two spaces, the turn in four digits
  (`main_screen::save_name`).

## Options (`Moo3Prefs.ini`)

The game writes `Moo3Prefs.ini` in its folder on first run. Its defaults
include `UISoundEffects=75`, `MusicVolume=50`,
`SpaceCombatSoundEffectsVolume=100`, `checkSitrepEveryTurn=1`,
`showCinematics=1`, `showMastersNotes=1`, `showDiploAnimations=1`,
`showSCDamageText=1`, `spaceCombatControlShelfUp=1`,
`MaxCombatsPlayerCanParticipateIn=-1`,
`MaxTimeAllowedForSpaceCombatInSeconds=600`.

Volumes: the screen shows 75 as 8 of its 11 bars, 50 as 5 and 100 as 11.
One step up from 50, confirmed, is written as 54, and one step down from 75
as 63; the untouched 100 is written back as 99. So the game reads a value
as value / 9 bars and writes bars x 9. The port now stores volumes the same
way and starts from the same defaults (`options::VOLUME_UNIT`), so either
program reads the other's file.

The GAME OPTIONS screen in the game also has rows the port does not keep:
reminder, alarm, help pop-up speed, UI animation, cursor, graphic detail,
the combat graphic detail and the combat scheduler.

## A Human game, turn 1

Human, everything else at the defaults above. The home world (`Unuk VI`) is
size 6 with 6 of 36 people. Its row on the PLANETS screen shows food 25,
minerals 18, industry 50, research 26, 327 AU, unrest 0, and a shipyard
that can build a Light Cruiser. The top bar reads food `25 / 6`, minerals
`18 / 13`, industry 50, research 70, `12 (51)`, Content, and AU `165 (+40)`.

FINANCE, Budget: additional research 14 AU, military budget 33 AU, unrest
0 AU, grants to planets 77 AU, 124 AU in all; Peace & Prosperity.

FINANCE, Ledger:

| | Turn 1 | Turn 2 |
|---|---|---|
| Treasury at the beginning of the cycle | 0 | 40 |
| Imperial tax revenue | 140 | 142 |
| Orion Senate trade | 25 | 25 |
| Total income | 165 | 167 |
| Military maintenance | 1 | 7 |
| Military grants | 33 | 37 |
| Additional research | 14 | 16 |
| Grants to planets | 77 | 86 |
| Total expenses | 125 | 146 |
| Net | +40 | +21 |
| Treasury at the end of the cycle | 40 | 61 |

EMPIRE: the colonisation policy starts Off for the player.

### Against the port

Two causes of the gap were found in the code and fixed (plan 7.4, part
2; `docs/reverse-engineering/ai.md`, "Making a game" and "The finance
adviser"):

* Making a game ages the galaxy once, so turn 1 opens with taxes,
  output, research and senate trade worked out. The port did not.
* The finance adviser sets the budget when the person's turn opens.
  The port had no adviser, so a person's budget stayed at its starting
  shares, which cost nothing.

With both, a Human player on galaxy B (Average difficulty, the original's
game was Easy) opens turn 1 with 119 AU of taxes, the same in the
treasury, and a budget of 62 AU of grants to planets, 10 of military
grants and 31 of additional research, against the original's 140 AU of
taxes and 77, 33 and 14. Still different: the home world's output
(different galaxies and difficulty, so not yet comparable figure for
figure), and the 25 AU of senate trade (the port's Human empire on galaxy B
has no senate seat). Military maintenance is 1 AU on turn 1 in both. Reading
the original's saves (7.5) will allow a like-for-like check.

## Saves

`SaveGameFiles\HUMAN  Turn 0001.gam` (1.64 MB), `... Turn 0005.gam` and
`... Turn 0010.gam` (1.69 MB), and an autosave every turn in
`SaveGameFiles\AutoSaveHistory`. These are the samples for 7.5. They are
kept outside the repository.

What the port reads from them (`moo3_data::gam`, see
[`save-files.md`](../reverse-engineering/save-files.md)): the Human
empire has 140 AU of taxes, a gross product of 1337 and 165 AU in the
treasury at turn 1, as the screens showed; at turns 5 and 10 its budget
shares are still the adviser's turn 1 ones (254, 109 and 47
thousandths), while every computer empire's change each turn. A turn 1
save still has the starting shares, so the adviser's orders are carried
out with the turn.

## One turn from each autosave (passes 121 to 219)

`crates/moo3-sim/tests/autosave_compare.rs` loads each of autosaves 6
to 9 and plays one turn with no orders. It then sets each computer
empire against the next save: 4 turns of 9 empires, 36 empire turns.
After pass 219 the exact matches are:

| Figure | Matches |
|---|---|
| Taxes: empire, planet, system rates | 36 of 36 |
| Maintenance (item 9) | 36 of 36 |
| Unrest (item 3) | 34 of 36 |
| Gross product | 32 of 36 |
| Taxes in | 32 of 36 |
| Research (item 2) | 30 of 36 |
| Grants (item 0) | 29 of 36 |
| Military grants (item 1) | 29 of 36 |
| Treasury | 22 of 36 |

The last passes were found by logging the running original with a small
debugger. It is kept outside the repository, in `MOO3_RE/sched`. It
puts breakpoints on function entries, and on their return addresses to
read results, then compares the original's figures with the port's for
the same planet:

* pass 217: the split's ring-list walk and empty governors;
* pass 218: the finance adviser's sums;
* pass 219: a queued factory's supplies.

**What is left comes from random draws.** The port draws from its own
streams, not the original's generator, so a computer empire's random
choices on the same turn differ. The misses we followed to the end are
of that kind:

* **War footing.** The footing is 1 plus one for each total-war border
  policy, less one for each quiet front. The border policies change by a
  draw each turn (`military_ai::border_policy`). From autosave 6,
  QM-723 goes to footing 2 in the original and stays at 1 in the port.
  Maarag and Elaraa differ by one on other turns. The footing sets the
  military's band, so their military grants and the items after them
  differ.
* **Spy money.** A computer that wants spies spends a twentieth of what
  is left per level of risk, and one turn in ten half of it more. From
  autosave 6 the port's Maarag drew the extra half (119 AU), the
  original's did not. Its planet split, its adviser's inputs and its
  band all match the original there (216/181/41; spending 886, military
  376).
* **The governors' picks.** Which item a governor adds is drawn by
  priority. A different pick changes the next turn's queues and split.

The treasury misses that remain follow at least partly from these.

## Measured again on main (2026-12-18)

A new game overwrote `AutoSaveHistory`, but a copy of autosaves 6 to 10 is
in `MOO3_RE/savegames_backup`. Today's counts for it and three other games
are the floors in `crates/moo3-sim/tests/floors` ([floors.md](floors.md)).
The compare was run on main
(`4ed2f9d`, after plan rows 5.10 and 5.11) on the two games that are
kept. Exact matches of computer empires against the next save, with the
count without empire turns a random event struck in brackets:

| Figure | LAN game, turns 1 to 5 | Long game, turns 30 to 100 |
|---|---|---|
| Taxes: empire, planet, system rates | 36 of 36 (30 of 30) | 654 of 654 (530 of 530) |
| Maintenance (item 9) | 36 (30) | 652 (528) |
| Unrest (item 3) | 31 (25) | 360 (294) |
| Region unrest | 31 (27) | 164 (136) |
| Gross product | 29 (24) | 97 (77) |
| Taxes in | 29 (24) | 116 (93) |
| Research (item 2) | 15 (14) | 344 (276) |
| Grants (item 0) | 16 (15) | 307 (249) |
| Military grants (item 1) | 12 (11) | 297 (241) |
| Treasury | 10 (9) | 43 (34) |

The probe asserts none of these counts; it only prints them.

## The original's screens (turn-100 save, 2026-12-16)

Read from the running original's 8 bottom tabs and the SitRep, as a
checklist for the port's screens (7.8). The window was small, so fine text
may be misread. Not looked at: the map's right-click menus, the combat
screens, Leaders, Development Plans, Ledger, Orion Senate, Foreign Matrix,
History, Status, Fleets, Matrix, and options, save and load.

* **SitRep:** red, yellow and green rows; filters for each colour, built task
  forces, migration, breakthroughs, espionage, military construction and
  construction; planet names are links.
* **Top bar:** credits, TURN, galactic cycle and turn.
* **Technology** (Research, Matrix): a slider per school with lock, % and
  level; upcoming possibilities; info pane; items with turns left; the
  selected item's figures; research points now and next turn.
* **Finance** (Budget, Ledger): opens on Budget. Sliders for extra research,
  military, budget and grants with a total; Selected Option Information;
  Financial Policies (Military-Political Economy, General Budgetary Policy,
  Tax Levels) with Peace & Prosperity to Holy War.
* **Empire** (Policies, Development Plans): categories Colonization,
  Bureaucracy, Regional Zoning, Government Type and Labor, each with
  options and explaining text.
* **Personnel** (Leaders, Espionage): spy recruiting by mission, the
  training list with cost, turns left and delete, agents in the field,
  spy upkeep.
* **Foreign Office** (Diplomacy, Orion Senate, Foreign Matrix): message
  in-box with portraits, new exchange, incoming messages.
* **Planets** (Information, Location): portrait, size, gravity, fertility,
  minerals, ruler, population; four filter drop-downs and checkboxes; send
  ship, colony ship and migration buttons.
* **Shipyards** (Ship Design, Fleets): new and current designs; size,
  class, mission, stealth, auto-build; Weapons, Engines, Defense and
  Specials lists; item info; quantity; capacity bar; add and confirm.
* **Victory** (Overview, History, Status): empire to look at; power rank,
  species, senate standing, interest, government, economy, forced labour,
  heavy foot, allies, enemies, rules of engagement, naval balance.

The port's screens were set against this list on 2026-12-17 (turn 1 of a
Quick Game): every tab and sub-tab existed but most were bare (no school
sliders, Finance opening on the Ledger with no Budget, no Espionage or
Diplomacy tabs, empty ship part lists). Rows 6.9 and 6.10 (PRs 372 to 377)
filled them out after that, so the list needs checking again in 7.8.

## Between turns: the combat scheduler and "Resolving Remaining Space Combats" (8.1, 2026-12-21)

cthis's capture of the original (`docs/Screenshot Audit/Project
Screenshots/RemainingSpaceCombats.png`, 800 by 600): after the combat
scheduler, the whole screen is the purple sky with a cloudy planet along
the bottom, and "Resolving Remaining Space Combats" on two lines,
centred near the top, in a lavender that is the white words at 0.65
opacity. No count, bar or button. A QA shot of the original's scheduler
showed its rows starting on Cede Control. Both are traced in
`reverse-engineering/ui-layouts.md` ("Resolving Remaining Space
Combats"). The port now shows the same panel after NEXT PHASE or CEDE ALL
once the battles chosen are closed, and its rows start on Cede Control;
its screenshot set against the capture is in
`%USERPROFILE%\MOO3_RE\resolving\compare_orig_port.png` (same picture,
words, place and colour). Left: the twinkling stars, the sound, and how
long it stays (the original's lasts until the others' battles are
fought; the port's 0.8 seconds).

## Hot keys and help text (9.21, 9.22, 2026-12-23)

Watched on the turn 200 Klackon save at 800x600.

* `?` opens the hot key list (`MainUI_Hotkeys`) over the galaxy map, which is
  dimmed behind it. CLOSE is at the bottom right. It is not in GAME MENU.
* The function keys do not do what that list says from F6 on. F2 Technology,
  F3 Finance, F4 Empire and F5 Personnel are right; F6 opens the FOREIGN
  OFFICE, F7 Planets, F8 Shipyards and F9 Victory. The list says F6 Planets,
  F7 Shipyards, F8 Victory.
* The program's key table (`0x41b6d8` to `0x41b99c`) agrees with that. It also
  has `<` and `>` do what `,` and `.` do, the previous and next planet. The list
  says first and last, which they are on a planet screen that `c` opened, where
  Shift makes the arrows go to the ends. `g` closes every open screen; and Shift
  with the middle mouse button ends the turn. All the keys:
  [ui-layouts.md](../reverse-engineering/ui-layouts.md), "The main game's hot keys".
* Seen by QA (2026-12-25, the same save): `s` goes Voross, Achird, Jobe,
  Bleoberis, Drakka; `f` goes from fleet to fleet and opens the fleet panel; `c`
  right after loading opens Voross III; `-` on a planet screen goes back to the
  map; Escape with a star's box open asks whether to end the game, the box still
  behind; `n` and `w` do nothing. With the borders on, the stars have their
  owners' colours.
* Going back to a department opens the tab it was last on.
* The keys do nothing while a MASTER'S NOTES box is up.
* Help text shows only when HELP POP-UP SPEED (`helpTextDelay`) is not Off,
  and 0, which this install had, is Off. The next steps are Normal and Fast.
* The box is dark blue with a light blue edge and a drop shadow, about 160
  pixels wide, as high as its text. One corner is cut by a light triangle, the
  one nearest the control: it opens below and beside the tabs at the top, and
  above the department buttons at the bottom.

## The galaxy map on the first turn (9.43, 9.71, 2026-12-23)

From `t0.png`, the first turn of the `HUMAN` game at 800x600, dimmed to
half by a MASTER'S NOTES box.

* A lane known at one end is white, three pixels wide, its middle twice as
  bright as its sides (19 and 9 of 31).
* Small specks of dust lie between the stars, always in the same places.
* Red stars inside a nebula look pink: the nebula's light is added over
  them.
* Star names are about 9 pixels high in capitals.
