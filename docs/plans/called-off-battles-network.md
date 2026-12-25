# A battle the computer would call off is still the player's (rows 4.8, 8.1)

**Seen (QA, copy B round 62, section 195, build 63dc8ac).** In a two-player
game a battle at the other player's home, Amoenta, was drawn on turn 54. From
turn 55 to 105 the Combat Scheduler never opened there again, and the SitRep
said "no combat occurred" every turn, on turns 101 to 105 at war too.

**Cause.** Not the draw, and not the relation. QA's autosave of turn 105, played
again turn by turn, finds the battle at Amoenta every turn. The computer's
missions for it are Blockade Planet for the visitor and Defend Planet for the
owner, and those two call a fight off. That is only a
proposal: the people in the battle choose in the scheduler. But
`moo3_net::battles::needed` stopped a network turn only when a battle had a film,
and one called off has none. So nobody was asked, and the proposal stood. On
turn 54 a second battle, which did have a film, opened the scheduler, and there
the player could choose Assault Planet.

A one-player game shows the scheduler for every such battle
(`Hud::turn_done` goes by `TurnReport::schedule`).

**The original** pairs the missions, which is what calls a battle off, only once
every person in it has committed (`0x467680` kind 0, then kind 1). The scheduler
lists every battle of the player's, and the phase goes on only when each has
come to state 7 (`0x4b63c0`, `0x47f840`). Nothing leaves one out by its
missions. So the scheduler opens every turn the two meet.

## Steps

1. A test on two machines: ships that would both hold their position. The
   scheduler must come up, and a person who chooses Intercept Fleet gets a fight;
   with no choice the battle is called off. It fails before the fix.
2. `needed` goes by the turn's schedule (every battle with a person in it), not
   by the films.
3. No turn rule changes, so saves load as they are. But a build that stops for
   such a turn and one that does not cannot play together: `PROTOCOL` 40, and
   the save kept for it.
4. QA's saves again: how many turns now stop for the scheduler.
5. Write-ups, plan rows, handoff, PR; merge on green Windows and Linux.

## Outcome

Done 2026-12-25.

* The two-machine test failed before the fix (no phase ran at all) and passes.
* QA's game played again to turn 105: 57 turns have a battle with a person in
  it; 4 of them stopped for the scheduler before, all 57 do now.
* The same turns with the visitor on Assault Planet at Amoenta: turns 55, 80 and
  96 (no ships, no bases) are won without a fight and go on to the bombardment
  phase; turns 99, 101 and 104 (bases) are fought at the planet.
* The war QA saw end on turn 33 lapsed by the original's own rule
  ([diplomacy.md](../reverse-engineering/diplomacy.md): a war with no act of war
  in it ends by chance after some turns), and the SitRep said so. It has no
  part in this: neutral empires fight too.
* Not tried with two real clients.
