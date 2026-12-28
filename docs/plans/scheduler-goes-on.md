# The Combat Scheduler goes on as the original's (rows 8.1, 8.2)

**Seen (QA, copy B, turn 202 KLACKON save, build 50ea47ca).**

1. After a bombardment the original greys the row's radio buttons and CEDE ALL; the port left both lit.
2. After DONE on a ground battle the original goes on to the next turn; the port waited for NEXT PHASE.
3. The ground battle opened on Limited Resistance in the original and on Trap in the port.

**The original** (traced in the program; addresses in
[ground-combat.md](../reverse-engineering/ground-combat.md), "How the last two phases go on"):

1. A finished row's radio buttons are disabled in both phases, and CEDE ALL once every planet is done. DONE on
   ORBITAL ATTACK builds the page anew, with every row on AI Control again.
2. The first two phases wait for NEXT PHASE or CEDE ALL. The ground phase does not: it ends by itself once every battle
   is fought and the report of the one the player led is closed.
3. Dice. Both games draw the plan evenly from the same 15. The original's stream comes from the planet's
   place in a table of seeds, so one save gives the same plan each time. The battleground follows from the plan.

## Steps

1. `orbital.rs`: grey the finished rows' choices and CEDE ALL; the rows go back to AI Control after ORBITAL ATTACK.
2. `invasion.rs`: grey the finished rows' choices; the choices shown go back to AI Control after a battle.
3. `main.rs`: the ground phase ends when its last battle does, in a network game as "done with the phase".
4. Nothing for the plan. No turn rule changes, so no new protocol, past rule or kept save.
5. Tests for each, the network scheduler's tests, a running window on the QA save, then `driver.sh check`.
