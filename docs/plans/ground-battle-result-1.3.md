# Plan: the ground battle's account tells who won in 1.3 (follows row 10.23)

QA: a side that lost reads "Tactics: Attacker Echelon  result: Succeeded", with 3 and with 0 of 12 units left. cthis chose on
2027-01-02 to fix it in 1.3 (bug 240 of [original-bugs.md](../original-bugs.md)). A game of the original's keeps the line.

## What "Succeeded" is

Neither the battle's outcome nor a roll for the plan. `0x599980` (attacker) and `0x599a40` (defender) look only at the plan's number: 0 or 23,
which no battle has, gives another word, and every other plan gives "Succeeded". So it says nothing, and nothing is lost by replacing it.
Read from the program's code (earlier notes in [ground-combat.md](../reverse-engineering/ground-combat.md)), not watched with a debugger.

## What changes, in a game of 1.3

1. After "result:" stands what came of the battle for the side the line is about, in the words of the battle's row on the ground combat page:
   VICTORY, GAINED GROUND, STALEMATE, LOST GROUND or DEFEAT (`invasion::outcome`, one place for both). "Tactics" is the reader's side, "EnemyTactics" the
   other's, so the two lines are opposites, and in a network game each player's window mirrors the other's.
2. An ambassador who refuses our counter-offer to a gift of theirs says that the gift is taken back too (it is, since protocol 172). Before, only "we will
   not add X". Three manners, with and without the goods named.

Client only: no turn rule, message, save or protocol number.

## Steps

1. Tests in both versions, both sides and all five results; the answer to a counter-offer on a gift. Then the code.
2. Format, Clippy, the client's tests.
3. original-bugs.md, ground-combat.md, project plan, handoff. Merge after PR 929, with main taken in just before.
