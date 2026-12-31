# Parity floors

`crates/moo3-sim/tests/parity_floors.rs` fails when the port matches less of
the original's own saves than it did. It plays each save of five games one
turn with no orders, eight times with other dice, counts the figures that come
out as the original's next save has them, and sets the mean against the floors
in `crates/moo3-sim/tests/floors/`.

| Floors | Game | Saves, under the folder of `MOO3_PARITY_DIR` |
|---|---|---|
| `early.tsv` | Human, turns 6 to 10 | `savegames_backup/AutoSaveHistory` |
| `lan.tsv` | network game, turns 1 to 5 | `savegames_backup/LanGame_2026-12-17` |
| `long.tsv` | long game, turns 30 to 100 | `longrun` |
| `late.tsv` | Klackon, turns 196 to 200 | `saves_install_2026-12-23/AutoSaveHistory` |
| `turn250.tsv` | begun under auto-run, loaded and played on without orders, turns 241 to 251 | `floors_late` |

The saves are the original's and never go into the repository. Without them,
as on GitHub, each test says `skipped: parity floors, ...` and passes, so a
green CI run says nothing about these counts: **run it on cthis's PC before
merging a change to a turn rule.**

## Run it

```bash
MOO3_INSTALL_DIR="C:/GOG Games/Master of Orion 3" .claude/skills/run-moo3/driver.sh parity
```

The driver takes the saves from `MOO3_RE` in the home folder unless
`MOO3_PARITY_DIR` names another, and fails if a set was skipped.

A failure names each figure that dropped, with its floor and what it was when
the floor was set. To see which planets or empires miss, run the probe that
prints them: `autosave_compare`, `battle_compare` or `landing_compare`, with
`MOO3_COMPARE_DIR` set to the folder in the table.

## Raise a floor

When a change makes more figures match than chance would, the table marks them
`can be raised`:

```bash
MOO3_INSTALL_DIR="C:/GOG Games/Master of Orion 3" .claude/skills/run-moo3/driver.sh parity raise
```

This writes the higher floors, adds figures that have none, and never lowers
one. Commit the files with the change. To lower a floor (a rule now follows
the original, and a figure that matched by luck no longer does), delete its
line, run `raise`, and say why in the pull request.

## How a floor is set

`raise` plays 32 dice instead of 8, to see how far chance moves each figure. A
figure that no dice move has its floor at the count itself. For the others the
floor is under the mean by four standard errors of the difference between the
mean of those 32 and of eight others, so a change that only shifts the dice
passes. To check that, play other dice: `MOO3_PARITY_DICE_FROM=100` starts at
the hundredth.

A folder that holds other saves than the floors were measured on is skipped,
not compared. For a new set, add a test with its folder and run `raise`.
