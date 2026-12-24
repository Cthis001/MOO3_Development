# New games: a fresh galaxy, the opening treasury, the autosave, the empty SitRep

2026-12-24, on main `7375793`. Four faults cthis's QA saw as a game starts.
A failing test comes first for each fix. The original's behaviour is kept,
bugs included.

## 1. The same galaxy every game

* Fault: `main` rolls the seed once, and only with `--menu`; every game made
  after that reuses it (menu, QUICK GAME, the game menu's New Game, a hosted
  lobby).
* Fix: one client type hands out the seed of each game made. `--seed N`
  gives N every time; else each game gets a fresh one. The opening game of
  a run without `--menu` keeps its default seed.
* Tests: two games differ; `--seed` repeats; a guest gets the host's seed.

## 2. 4,098 AU on turn 1

* Idea to prove: an abandoned colony's `mAddGold` paid as the game is made.
* Sweep seeds with the install's rules: treasury and home system specials of
  each empire. Read `0x404780`, `0x405260`, `0x4062d0`, `0x406820`,
  `0x4c62d0`, and the original's own turn 1 saves.
* Fix: the original's order and what it leaves behind, for every empire.

## 3. The autosave (`0x4b1390`, row 8.12's Gap)

* Trace: when, how often, the number, what is cleared, who writes it in a
  network game, and how LOAD GAME lists it (`0x4b0ba0`).
* Fix: `saves::autosave` writes the session's record to
  `AutoSaveHistory/AutoSave_%05d.moo3save` after each turn, played here,
  over the network, by auto-run or played again. Not for staged games,
  games with no record, or offline scripted runs (no `--menu`, no
  `MOO3_SAVE_DIR`). A failed write is only reported.

## 4. The empty SitRep

* Trace the condition in `0x450220`, `0x4516b0` and `0x4ee890`.
* Fix: work the lines out first, then open the SitRep (or let it wait
  behind a Master's note) only when the original would.

## Last

fmt, clippy, the whole suite with the install, soak and hashes, then the
real client: two games in a run, ten turns of autosaves, a quiet turn, an
autosave loaded. Then the write-ups, the verdict table, the plan's status
and `handoff.md`.

## Outcome (2026-12-24)

1. **Seeds.** Cause as described. `moo3_client::seeds::Seeds` hands out one
   seed a game. A game hosted with `--host` to be played is fresh too;
   scripted runs (`--screenshot`, `--turns`) keep seed 1 for their opening
   game. Tested: two games differ, `--seed` repeats, a lobby's guest starts
   from the host's seed.
2. **The opening treasury.** Half right. The money is an abandoned colony's,
   but the original's order is the reverse of the guess: specials first
   (`0x6c8240`), homeworlds after (`0x405260`), as new planets that never
   have one. The port did it the other way round. An abandoned colony on
   another planet of the home system still pays on turn 1, for people and
   computers: that is what the original's code does, though no save at hand
   shows it. Seeds before and after, and what the saves say:
   [`planet-specials.md`](../reverse-engineering/planet-specials.md), "At
   home". No golden hash changed: the fixtures' games have no homeworlds.
   Every new game with the install's rules differs from before for one seed.
   The save version (16) and the protocol (18) stay: the formats are the
   same, a played save from an older build is stopped by its state hashes,
   and two builds do not play together.
3. **The autosave.** As planned; traced in
   [`save-files.md`](../reverse-engineering/save-files.md). `history.dat` is
   kept too, so the interval can be changed as in the original. LOAD GAME and
   RESUME GAME list the autosaves, SAVE GAME does not (the original does).
4. **The SitRep.** Traced in [`sitreps.md`](../reverse-engineering/sitreps.md),
   "When it opens by itself". The port's own lines are listed but do not open
   it.

Played in the window: a quick game over ten turns kept autosaves 7 to 11, the
SitRep stayed shut on the one turn without news (9), autosave 9 loaded at the
same map and figures, and a second quick game in that run had another galaxy
and left only its own turn 1 autosave.

Left: the original opens the SitRep after a load too when the save has
reports; the port did not until row 8.5, part 3.
