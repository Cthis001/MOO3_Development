# Handoff: a computer empire keeps all its troop transports or none (row 7.4), 2026-12-31

## What this thread did

[Plan and figures](../../plans/transports-all-or-none.md). Network protocol 146 (145 belongs to PR 873).

* **The transport of the last handoff is a rule, and not one about loading.** Each turn a computer empire should send home the
  troop transports whose target nothing of its own attacks. The original looks for the wrong star: that of the last group of
  free warships, for every transport. So it keeps them all or sends them all home (original bug 232, `0x630a50`). Loading
  a save only makes it show, since every fleet is then looked at again (bug 104, unchanged, still for original saves only).
* Kept as the original has it, in every game. Turns already in the port's saves play by the old rule
  (`PastRules::transports_by_own_star`).
* **Evidence:** 11 of 11 transports in unbroken original games, 21 of 21 empire-turns after a load (the old rule: 2 of 21).
* From the original's save of turn 201 Tania II is now left to nobody on turn 203, with each of 6 dice, as in the original.

## Left, as leads

* One transport in the unbroken games is kept against the rule: `research137/games/p5_3_101_d1`, turn 222, empire 3, bound for
  star 13. With no free warships the original reads what was left on its stack; what that was here is not known.
* The two other leads of [the Tania handoff](../tania-owners/handoff.md) (the way round to Pinell, Tania IV's people on
  turn 204) have other causes and are still open.
* What [the thread on the returning player](../back-from-another-address/handoff.md) and those before it list under "Left" stands.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* A transport one turn old is on the military's list, older ones are not: count only those (`TaskForce::fresh`).
* `MOO3_RE/tt145`: `zz_cont.rs` lists what became of each new transport in a folder of saves, `zz_load.rs` sets the port with the old
  and the new rule against the original's next save (`load.sh OUT LIST DICE RELIST`; RELIST 1 only when the turn followed a load).
