# Handoff: ground battle reports tell the truth in 1.3 (row 10.23), 2027-01-01

Status lives in [`docs/project-plan.md`](../../project-plan.md).

## What this thread did

[Plan, with every change](../../plans/ground-reports-1.3.md). Bugs 73, 74, 75, 134, 190, 191 and 192, and the two texts of
[battle-texts](../../plans/battle-texts.md). Words only: no outcome, save, hash or protocol changed, and games of the original version
read as before.

* `radio::report_v13` is the report of 1.3. `capture_technologies` still calls the original's in both versions: **keep it so**, or the
  technology a conquest captures changes.
* The Combat Scheduler counts a planet under assault from the start (`scheduler::rows_of`, `Scheduled::recount`).
* Found on the way: the attacker's Retreat, Fighting Withdrawal and Ambush also read the row before their own, and the battleoids' words
  are filed under another name.

## Recordings

Every line 1.3 tells has its recording. These have words but none, and no table names them, so they are not used: `RSUBARW1`, `RSTFRL02`,
`RSTHAL02`, `RSTTRW02`, the openings (`RSInAt`, `RSInDe`), won, lost or drawn (`RSWLD`), the species' (`RSS`), the opponent's plan (`RSO`),
broken morale and the command center's (`RSEMB`, `RSECC`).

Nobody has listened to whether the battleoids' five voices say the words now shown with them; the names alone match them.

## For QA

A new game of version 1.3, with troops landed on an enemy planet. Choose Control Combat in the ground phase and press READY.

1. Win: the plan's line says it worked. Lose ground or the army: it says it failed, and the last line says ground or the planet was lost.
2. The plan spoken of is the one picked. Try Ambush and Retreat.
3. Sides of about the same strength: nobody is outnumbered. Three times the enemy: "overwhelming" or the like.
4. The unit line is of your most numerous type, and appears once at most. With battleoids it has words, not `RSUBARW2`, and the voice says
   the same.
5. Allow chemical weapons alone: "Special weapons: Chemical".
6. The theater's region has the number the planet's own screen gives it.
7. CEDE ALL in the ground phase: "Resolving Remaining Ground Combats".
8. Combat Scheduler: change to Assault Planet and commit. The enemy never has more left than it brought.
9. Load a game of the original version: all of it is as before.

## Leads, not changed

* The account says "result: Succeeded" for both sides, the loser too. Fixed since ([handoff](../ground-battle-result-1.3/handoff.md)).
* The same event can be told twice.
* Two of the six stalemate lines say the forces are equal (`RSESLL02`, `RSESLO01`), also beside a line that one is outnumbered.
* A defender who held with Limited Resistance hears that land was taken: both its winning lines say so.
* The sheet's heading puts "Outnumbered" at 1.25 to 2.99 times. 1.3 begins at 2, as chosen.
