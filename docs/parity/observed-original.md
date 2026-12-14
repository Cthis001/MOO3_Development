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
figure), military maintenance (not in the port), and the 25 AU of senate
trade (the port's Human empire on galaxy B has no senate seat). Reading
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
