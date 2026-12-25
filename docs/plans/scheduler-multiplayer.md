# The combat scheduler in a network game (rows 4.8, 8.1)

**Seen (QA, copy B round 55, 176 to 178).** In a two-player game the Combat
Scheduler closes by itself after about 10 seconds and the battle is fought by
the computer. A player in no battle is not told that others are fighting.

**Cause.** `moo3-net/src/battles.rs`: every machine counted its person as done
3 seconds after the battles' films would have ended by a clock that ran from
the moment the turn was worked out. QA's battle lasts about 6 seconds, so a
person still choosing was done after about 9. A one-player game has no such
clock.

**The original** (traced in the program; addresses in
[combat-and-columns.md](../reverse-engineering/combat-and-columns.md), "The
scheduler in a network game"):

1. A battle starts when every person in it has committed. Nothing else starts it.
2. The only clock is the host's SCHEDULER TIME LENGTH (none by default).
   It shows the countdown on every machine; at the end it presses CEDE ALL.
3. Each side goes in with its own person's mission. The other's choice is not
   shown. Whoever watches or controls sees the battle; whoever ceded stays on
   the scheduler, with the row IN PROGRESS until the battle is over.
4. The phases (space, bombardment, ground) are everyone's: a person with
   nothing (more) to do in one sees its "Resolving Remaining ..." panel.

## Steps

1. `moo3-net`: `BattleInput` and `BattleTick` carry a step. The host keeps
   each battle's commits, starts it (`Started`) when all its people have
   committed, with its clock from there; tells when it is over (`Settled`);
   and ends each phase when everyone is done with it. No time runs out here.
   Missions count until the battle starts, both people's.
2. `Settings::scheduler`: the host's time length, in the start and the save.
   `PROTOCOL` and the save's `VERSION` go up; no turn rule changes.
3. Client: COMMIT waits for `Started`; rows IN PROGRESS; the panels by
   phase; the host's time length until the player confirms their own options.
4. Tests: a person who waits long past the film's end keeps their choice; both
   missions count; one cedes and one controls; a person in no battle; one who
   drops out. One-player tests unchanged.
5. Two clients on one PC, then a one-player battle.

## Outcome

Done 2026-12-25. Two release clients on one PC, in new network games (127.0.0.1):

* Left alone for over 100 seconds, the scheduler stayed as it was on both.
* One on Control: IN PROGRESS on theirs, nothing changed on the other's. The
  other on Cede: the battle opened for the first only, and both then had the
  finished row. NEXT PHASE on one showed the panel until the other pressed it.
* Both on Control: the battle opened on both, clocks in step, and orders of one
  showed on the other's.
* The host's limit of 1 minute counted down on both and ceded.
* One player, turn-200 save, Pinell: as before.
* Two pictures were wrong and are put right: the tile behind IN PROGRESS was
  at full strength, and the enemy's name went green.
