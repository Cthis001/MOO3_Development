# Plan: a battle nobody fought costs no planet in 1.3 (row 10.9)

Bugs 108 and 220 of [`original-bugs.md`](../original-bugs.md), both chosen for 1.3 by cthis (2026-12-31). Games of 1.3 only:
the original's games and every older save play as before, with the same dice and the same hash.

## Today

* `bombardment::won` bars the winning side from every planet at a star where it "did not win" some battle. A battle that
  the missions called off has no winner, so it bars them too (bug 108).
* `battle::found` counts both sides' strength before the star's first battle. `battle::plan` lets a side win a planet at once by
  asking for the planet's ships only, and with both sides gone a coin names a winner (bug 220).

## The rule in 1.3

cthis, 2026-12-31: "I'd like to clarify if the other ships blockade it should still block the transports. Only proceed if
no battle." And: "if it's an ally blockade then troops can land, if it's independent or hostile player than blockade holds."

A is the side that won a planet of B's. C is an empire on neither side of that battle.

1. **Bombarding.** A called-off battle bars nobody. A battle fought and lost, drawn or timed out bars A from bombarding and
   landing, as before.
2. **Landing.** A may land too, unless a C blockades: it went into a battle at the star on Blockade, against A or
   against the planet's owner B, and still has ships there after the turn's battles that did not get away. Orbital ships are none.
   C is judged by its mission in the schedule, not by what came of that battle: computers' battles among
   themselves are never called off. The `blockaded` mark of a system is not asked: every called-off battle sets it for both.
3. A C allied with A (a defensive or full alliance, `Diplomacy::allied`) blocks nothing, nor one that A beat this turn, nor one on any
   other mission. One at peace with A, or in a lesser treaty, is independent, and its blockade of B holds, though it has no battle with A.
4. **While landing is blocked** nobody of A's side lands: not by LAND TROOPS or LAND ALL TROOPS, not by the computer's
   step. The page greys both buttons, as it does when no transport is left (`Figures::landers` is 0). The computer acts as
   if no troops were aboard, so it does not bombard softly for a landing that cannot come. The troops stay aboard.
5. **A star's later battle** (bug 220) counts only ships still there: in the strengths shown, and in who wins. A side with no
   ship left takes no planet at once; lost defenders do not keep a planet from being taken at once; with both sides gone nobody
   wins and the battle counts as called off.

Missions are still chosen before the first battle, as in the original. A ceded battle, and one past the limit of battles to
watch, is fought by the computer, so neither is "never fought".

## Steps

1. Tests first: in `bombardment.rs` (a battle called off, C on Hold or Blockade, person and computer, C gone, a draw, the original's
   game) and in `battle.rs` (a later battle's strengths and winner).
2. `PastRules::called_off_counts_as_lost` for 1.3 games of protocols 145 to 148, and one question on `GameState` that asks it with the edition.
3. `bombardment::won`, `Place`, `battle::fight_scheduled_battles` and `plan`.
4. Protocol 149, `rules-149.moo3save`, the lines in `past-battles.txt` and `past-ruins.txt`. Again once 147 and 148 are merged.
5. Plan row, bug rows, `ground-combat.md`, `combat-and-columns.md`, handoff.
