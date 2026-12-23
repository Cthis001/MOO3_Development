# Music in a game

How the original chooses the music while a game plays. The port's
loader is `moo3_data::music` (`table`, `MusicTable::track`, `find`), and
the client plays the tracks through `audio::Audio::mood`.

## The table (`Music.txt`, `0x4f2120`)

`Music.txt`, among the rule spreadsheets, has three tables:

* `NumBattleMusicFiles`: one row for each of the four battle moods
  (`Buildup`, `Conflict`, `Defeat`, `Victory`). The `FileBaseName`
  column gives the name, and there is one count column for each species
  family (`0` to `7`, and `19` for the New Orions, whose counts are 0).
* `NumDiplomaticMusicFiles`: one row, `Diplomatic`, with one count for
  each race. The race key is the species digit followed by the race
  number (`00` Human to `72` Grendarl), and `190` is the New Orions.
* `NumNavigationMusicFiles`: the map music's base name for each race.
  Every race has `UINavigation`.

The music object (vtable `0x8d67d0`) keeps the base names in a list and
the counts in maps keyed by those strings.

## Choosing a track (`0x4ada50`, `0x4f25b0`)

`0x4ada50(slot, mood)` reads the empire's species and race (empire
vtable `+0x174`, `+0x178`, with the race number from `0x6cb1d0`). The
moods are 0 Buildup, 1 Conflict, 2 Defeat, 3 Victory, 4 Diplomatic and
5 Navigation. `0x4f25b0` then builds the file name:

* Moods 0 to 3: the base name, the species, `_`, a number drawn from 1
  to the count, and `.aif` (`Victory3_1.aif`).
* Mood 4: the same, but keyed by species and race (`Diplomatic31_1.aif`).
* Mood 5: the base name and `.aif`.

A count below 1, or a key that isn't in the table, leaves the name
empty. The number is drawn from the game's own random numbers
(`0x9d8bf4`). The port doesn't do that: drawing would change the
simulation's numbers. It draws from the clock instead. Every count in
the shipped table is 1, so the result is the same.

`0x4ad970` plays the name. Nothing happens when it is the track already
playing. Otherwise the old track fades out over 1,000 ms and the new
file is found by name: the names leave out the race family's folder,
and the New Orions' file is spelt `diplomatic190_1.aif`. A name that
finds nothing leaves silence.

**A missing track.** The table promises a Humanoid victory track
(`Victory0_1.aif`), but the install has none. Humanoid races (Human,
Evon, Psilon) win their battles in silence (`docs/original-bugs.md`).

## When each plays

| Caller | Mood | When |
|---|---|---|
| `tGameStatePlayingGame_v4` (`0x4d0280`), `0x42fb30`, `0x43bec0` | 5 | the game opens; the diplomacy screen closes; the combat screens close |
| `0x488530(0)` from the combat scheduler (`0x47f840`) | 3, 2 or 0 | the turn's space battles: Victory when the battles won plus drawn outnumber those lost, Defeat when fewer, Buildup when equal |
| `0x488530(1)`, `(2)` from the scheduler's later phases (`0x484dd0`, `0x486a30`) | as above | the bombardment phase, then the ground one |
| `tGameStateSpaceCombat_v4` (`0x4d9d30`) | 1 | a space battle is fought on screen |
| `0x434eb0` (diplomacy, `DiploRct`) | 4 | talking to an empire, in **its** race's theme |

`0x434eb0` is the in-box's VIEW INCOMING button (`ViewIncB`, set up by
`0x4355a0`). For the picked empire (`0x8f5508`), when it has messages
waiting, it plays mood 4 keyed by **that empire's** species and race,
then opens the first unanswered one. Nothing else plays mood 4. The
theme goes on until the diplomacy screen closes (`0x42fb30`, mood 5).

The port plays the results' mood while the combat scheduler shows, by the
battles finished on it so far, Conflict while a battle is watched (pass
206), and the map music otherwise. VIEW INCOMING on the foreign office's
DIPLOMACY tab plays the picked empire's diplomatic theme when it has
messages there (`main_screen::has_incoming`), until the foreign office
closes (pass 216). A battle watched meanwhile still plays Conflict.
