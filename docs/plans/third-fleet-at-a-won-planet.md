# Plan: a planet won while a third empire's fleet is there (row 8.2)

QA (6d1cec89, protocol 119), two players at war: the host attacks Phoelix V. From turn 98 to 115 a Gathaag fleet is in the system, "no combat"
with it. The host gets no bombardment and no landing, though the SitRep says the planet was attacked. Before that fleet came both worked. On turn 115
the host's fleet is destroyed in the first battle, yet the second row runs with strength 12 and the SitRep tells of an easy win.

## Steps

1. Replay QA's saves on the newest main, as they are and with the third fleet taken out.
2. The original's code: which won planets go to the bombardment phase, and when a battle is won at once.
3. The original's own saves: turns whose SitRep tells of a won attack, with and without another battle at the star.
4. If ours differs: fix it behind protocol 127. If not: a note and a test that keeps the rule.

## Outcome, 2026-12-30

**The original does the same. No rule changed; 127 is not used.**

| | Port | Original |
|---|---|---|
| Planet won, no other battle at the star, or all of them won | attacked from orbit | attacked: bombarded in 203 of 206 saves (a few are copies or replays of one turn); in two of the other three, copies of one save, the troops took the planet |
| Planet won, another battle at the star called off | not attacked | not attacked: Pinell V, turns 202 and 204 |
| Planet won, another battle at the star lost | not attacked | not attacked: Telum II, turns 70 and 85 |
| A fleet lost in the first battle, then a planet without bases | the second is won at once, the planet left alone | the same, read from the code only |

**Why.** The original leaves out a star where the empire did not win every battle, and a battle called off has no winner (original bug 108,
`0x475ec0`). The scheduler pairs the host's Defend with the Gathaag's Blockade and calls that battle off each turn. Whether a battle is won at once asks for
the defender's ships and bases, never for the attacker's ships (`0x467680`), and strengths are counted before the first battle (bug 220).

**QA's saves on main c453f784.** Turns 98, 99 and 114: called off, planet won, no attack. The same turns without the Gathaag's ships: Phoelix V is
bombarded each time.

**QA in the original** (2026-12-30): Pinell, turns 209 and 210, a third fleet there, planet battle won, no bombardment screen; turns 203 and 204, without
one, it came.

**For a player.** Intercept against the third fleet is a real battle; once it is won, or the fleet has left, the planet can be attacked again.
