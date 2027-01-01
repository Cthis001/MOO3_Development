# Handoff: three battle texts against the original (rows 8.1, 8.2), 2027-01-01

## What this thread did

[Plan and findings](../../plans/battle-texts.md). Texts only: turn rules, saves, messages and `PROTOCOL` are as they were.

* **"6 / 5" in the Combat Scheduler is the original's own.** It counts "began" by the computer's missions as the battles are
  found and "left" by those fought with, so a planet a person chose to assault is only in "left". Noted in
  [original-bugs.md](../../original-bugs.md). One case differed and is corrected: coming back from SYSTEM VIEW counts "began"
  again (`0x47f2ad`), so the row then says "6 / 6".
* **The two texts of a lost defence** are two of the three of one report, `SBDefendLost`. Nothing changed.
* **"We pounded them relentlessly, sir."** goes by the battle plan (Echelon's row) and by whether ground moved, in the
  original too. Hits and who won are not asked. Nothing changed; noted in original-bugs.md.

## Left

* All of it is read from the program. To see it in the original: a battle where the computer's mission is not Assault Planet,
  pick it, commit ("one more left than began" for the planet's side); then the same by way of SYSTEM VIEW, with a planet clicked (equal).
* Two choices for 1.3, cthis's to make: count "began" with the planet always, and give the loser of a ground battle the
  losing line on its plan (would go with row 10.23).
