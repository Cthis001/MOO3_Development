# Handoff: saves of older rules with destroyed buildings (row 7.1), 2026-12-30

## What this thread did

[Plan and outcome](../../plans/ruins-in-older-saves.md). Turns 88, 89 and 90 of `MOO3_RE/revolt90/saves` open again: 99c93d67 refused them at turn 80. No rule of
today's game changed, so the protocol number stays 121.

* PR 823 (protocol 117) lets what is destroyed on a planet count until the planet's next turn (`Planet::ruins`). By the rules before that, ruins were
  cleared after the orders and at the turn's end. But the rules until protocol 68 let planets build after the battles, so in the same turn
  they saw the ruins of the battle and dropped or moved what they were building.
* By an older rule nothing leaves a ruin now: `planet_buildings::collateral` is told, and every caller has to say it.
* New kept file `past-ruins.txt`: a game where much is destroyed, by every build's rules, the first 74 lines written by 366b56f0. On main's code before
  this, 39 of them come out wrong. **A new entry in `PastRules::ALL` needs its line there too**; the ignored tests write it.

## Checked

On this PC, saves only read: turns 88, 89 and 90 come out as saved, every turn. Of 579 different port saves in `MOO3_RE`, QA's folder and
`dist`, 159 cover all the rest, which are earlier turns of the same games; 146 of those open. The other 13: six are files of tests on made-up rules, and 366b56f0
refuses the other seven too. No parity figure is under its floor.

## Left

* What [the thread before](../idle-fleets-at-home/handoff.md) lists under "Left" stands.

## Traps

* A rule that adds something to the state has to be off at the place that makes it, not cleaned up later: other old rules move the turn's
  steps about and look in between.
* Many saves are earlier turns of another save. Load the longest of each game and the rest are covered: 579 files came down to 159
  (`prefixes.rs` and `loadall.rs` in `MOO3_RE/ruins122`).
