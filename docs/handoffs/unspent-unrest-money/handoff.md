# Handoff: unspent Unrest money and calm planets at Urna (row 7.4), 2026-12-29

## What this thread did

[Plan and outcome](../../plans/turn-108-treasury.md). No turn rule changed here and no protocol was used; PR 812 (merged) has the fix.

* QA saw the port gain about 450 AU on turn 108 with no ledger line. It is no payment: 532 AU were set aside for Unrest, the planets
  needed 59 with the loss on the way, and the rest stayed in the treasury. The original keeps it in the same way: in its own saves
  its next treasury is the port's to the AU, also where money was left over.
* The planets were too calm. Warships away on an expedition still guarded Urna against pirates in the port, so three to five of its
  planets had too little unrest on turns 102 to 105, and the Unrest money went to other planets instead.
  PR 812 (protocol 111) leaves those ships out. With it the leap on turn 108 is in 2 of 16 tries, and in 12 of 16 without it.

## For QA

On a build with PR 812 in it, play `qaB_mid_t100.gam` again. The treasury should start turn 108 near 356. A leap can still come on some
turn, when the planets happen to be calm: look at the Unrest line of the ledger before, not for a missing income line.

## Left

* On turn 101 of QA's original game the military grants finished a building at Urna V and passed over the space base at Urna III, which had
  been five turns in work. The port does the reverse with each of 4 dice tried. One case, cause not looked for.
* What the [last thread](../ching-revolts/handoff.md) lists under "Left" stands.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* The Finance screen's Unrest line is what was set aside, not what was spent.
* Unrest bought down on one turn is back on the next, so planets take turns: compare odd turns with odd ones.
