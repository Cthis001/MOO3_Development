# Plan: saves of older builds load, and stay that way (row 7.1)

2026-12-29. "PSILON Turn 0052", an autosave of QA's (`dea_t201`) and PSILON's turn 53 load in 0847e87e (network protocol 96)
but not in 582bcf55 or 639a41e6 (protocols 99 and 101).

## Steps

1. Load copies of the saves in the old and the new build, and find the first turn that comes out different.
2. Find the rule change behind it and fix that rule, not the check.
3. Keep what the old build's battles come to, by every build's rules, in a test.
4. Load every port save of QA's in the fixed build. Look at the open pull requests that change rules.

## What was wrong

* **PSILON stops at turn 16, its first battle**, not at turn 1 as the error said: that was the first attempt's turn, by today's
  rules. The state after turn 16 differs in one number, the count of random draws the hash holds: one too many.
* **#798 looks at each battle of the turn before the first is fought.** By the older rule (`later_battles_anew`) it looked
  again as each battle started. Until protocol 49 (`older_landings`) that look draws from the game's own dice, so they were
  counted twice. Any save with a battle turn from a build that old was refused.
* **Turn 53 loads in 582bcf55 only by its stored state**, which skips the turns before. #799 added a field to the state, so
  639a41e6 passes the stored one over and plays every turn, as [intended](../decisions/save-format.md#stored-states), and meets
  the same fault. It is not a second one.
* **The kept saves missed it** because their game has no space battle.
* **`dea_t201` has a fault of its own.** It is a game begun from one of the original's saves. The player's own AI gives its first
  orders as such a game opens, and #804 or #805 changed what those are (not traced which). `from_original_by` and `with_empires_by` set only some of the
  past rules for the opening, each by hand, so the new ones were missing and the start came out as today's.

## What changed

* `fight_scheduled_battles` looks at the battles ahead only by today's rule; who waits for whom is found without dice.
* The two ways a game begins set all of the past rules while they run. `SaveGame::replay_started` tries every build's start with that
  build's own rules, and a first turn that several builds share is played on from only once.
* The error names the turn of the attempt that got furthest.
* `past-battles.txt` and its test, and a test that a damaged save is refused at its turn and soon.

## Checked

On copies, in the built game on the original's files:

* PSILON turns 52 and 53, `dea_t201`, all 59 different saves in QA's folder, and 11 saves with a person's battle orders load.
* Of 197 older saves kept by earlier work, 0847e87e loads 184. All of those load, and 3 it refuses. The other 10 are refused by both.
* The lines of `past-battles.txt` come out as builds with those rules wrote them. The code before the fix gets the 22 oldest wrong
  (protocols until 49), so the test would have caught it. No rule of today's game changed.
