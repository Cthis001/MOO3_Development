# Handoff: the Technology screen's figures on a loaded save (part of row 7.14), 2026-12-28

Status lives in [`docs/project-plan.md`](../../project-plan.md).

## What this thread did

[Plan](../../plans/loaded-ruins-research.md). Network protocol 84 (83 is kept for how long Tania's battle lasts).

* **"Research points expected next turn" is right as an original save opens**: 36, 50, 48 and 48 on QA's custom Klackon saves
  (5 less before). It was not the custom picks: a ruin the player has found gives 5 research a turn, and a loaded game had that
  only from its first turn on.
* **Computer empires now get the 5 from ruins they found before the save.** The save names the finder by slot; the port read it
  as its own empire number, so they got nothing for as long as the ruin lasted. Games begun before play on the old way
  (`PastRules::loads_ruins_by_slot`).
* **The turn 1 research split is chance**, in both games: the save holds an even split and the ministry nudges it by dice as
  turn 1 opens. Later turns keep the player's split and agree. Do not reopen it from one game's difference.

## Left

* The other items of QA's Ithkul report: Nasak IV's Government DEA on turn 5, the "Government x1 IP" source on turn 6 and an
  Industry DEA's turns left on turn 4.
* Checked on the loaded state, not in a running window; the screen shows that same figure.

## Traps

* `crates/moo3-sim/tests/original.rs` takes one folder in `MOO3_COMPARE_DIR`, not a list split by `;`: with two it skips and
  passes. A pass in 0.00 seconds has checked nothing. The new test, `a_saved_empire_has_what_its_ruins_give`, needs
  `MOO3_RE/custom_picks/qa`.
* Numbers of empires inside an original save are slots (1 up for people, 24 to 31 for eight computers, 32 the Guardian). In a game
  with one person slot 1 happens to be the port's empire 1, which hides a missing `of_slot`.
