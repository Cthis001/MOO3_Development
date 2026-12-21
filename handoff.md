# Handoff: battle staging for combat QA (8.1, 8.2), 2026-12-21

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in one place,
[`docs/project-plan.md`](docs/project-plan.md) (rows 8.1 and 8.2). The
previous handoffs: star panel (8.3), `git show 3cb03f9:handoff.md`; Senate tab and SitRep wording (8.5, 8.6), `git show 6678bcc:handoff.md`; QA report v16 screen fixes (7.14), `git show a7455b6:handoff.md`.

## What this thread did

The cut sheet told QA to use `--battle` in the port, which did not exist.
Now it does. One PR. No player build.

- **Sim: `moo3_sim::staging::stage_battle(state, attacker, star, invade)`**
  (`crates/moo3-sim/src/staging.rs`). Not a rule of the original: it edits
  the state the way the sim's tests set up a battle. Deterministic (no
  draws, no clock). Target: the given star, else the home star of the
  nearest other empire that owns a planet there (skips the New Orions).
  Moves the attacker's first two task forces whose ships all have warp
  (armed first, then non-settlers, by id) there, clears their routes and
  duties, sets the ships' star, has the attacker explore the system (so the
  enemy planet's owner shows and a landing can be ordered), makes contact
  if none, sets war and total war border policy on both sides. With
  `invade`, 12 default troopers board the first task force and the result
  names the defender's capital orbit.
- **Client: `--battle space|invade` and `--battle-star N`**
  (`crates/moo3-client/src/main.rs`). Applied after the game is made or
  `--load`ed, before `--turns`. Attacker: the player (`--play`/`--load`),
  else the first empire after the New Orions. Refused with `--host`,
  `--join`, `--multiplayer`. `invade` also queues the player's Land Troops
  on the defender's home planet. A staged game cannot be saved
  (`Session::staged`; SAVE GAME shows "A STAGED BATTLE CANNOT BE SAVED"),
  since its record would replay without the staging. Prints one line saying
  what it staged.
- **Screenshot mode opens the ground report window** once the combat
  scheduler is done, as the window does after a turn (needed to see 8.2's
  screen in a `--screenshot`).
- **Cut sheet:** 8.1 and 8.2 "How to verify" in `tools/re/cut_sheet.py`
  give the exact commands; `function-cut-sheet.md` regenerated from it.
  The regenerated sheet also changed one 8.12 verdict line (the autosave
  one, `0x4b1390`) because `function-verdicts.tsv` and the sheet differ
  there ("and drops the oldest"); I kept the sheet's wording, so the tsv
  still lacks those words.
- Plan rows 8.1, 8.2: a "Staging ready" note (still Not started).

## How it was checked

- Tests in `crates/moo3-sim/tests/systems.rs`: `staged_battles_are_fought`
  (person attacker: the scheduler lists it; computer attacker: fought at
  once; same state hash on two runs), `staged_invasions_land`,
  `staging_refuses_what_cannot_be_fought`, and
  `real_staged_invasions_fight_on_the_ground` (needs the install: real
  rules, the troops land and a ground battle is recorded).
- `driver.sh check` with `MOO3_INSTALL_DIR` (result in the PR).
- Screenshots in `C:\Users\c_thi\MOO3_RE\battle_staging` (PNG beside each
  BMP): `space_new` (scheduler, new game, galaxy A), `space_next` (NEXT
  PHASE: the battle screen, 2 ships against 4), `invade_system` (system
  screen of the target), `invade_cede` / `invade_report` (ground combat
  window, Kled I), `load100_space` and `load100_invade` (the original's
  turn-100 autosave from `MOO3_RE/longrun`).

## What is left / seen

- **For 8.2 QA:** a landing is applied with the turn's orders, before the
  space battle, and its task force disbands, so the troop carrier is not
  in that space battle and the troops land under an enemy fleet. Check what
  the original does (the original's landing event is `0x59f920`).
- Staged starting fleets are small: the defender's home fleet usually wins
  (DEFEAT). Use `--battle-star` or a later save for a fairer fight.
- After an attacker is wiped out the pair can lose contact next turn
  ("lost contact" sitrep): they are still hostile, so this is harmless.
- The space and ground battle QA itself (rows 8.1, 8.2) is still to do.
