# Handoff: battles the computer would call off (rows 4.8, 8.1), 2026-12-25

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoff before
(how far a notch of the wheel goes) is in
[`docs/handoffs/wheel-distance/`](docs/handoffs/wheel-distance/handoff.md):
its "Left" still stands, as do the older handoffs it names.

## What this thread did

Plan and outcome:
[`docs/plans/called-off-battles-network.md`](docs/plans/called-off-battles-network.md).

* QA (copy B, section 195): after a draw at an enemy home, no Combat Scheduler
  opened there for 51 turns. The draw had nothing to do with it. A network turn
  stopped for its battles only when one had a film, so when the computer's own
  missions called the only battle off (Blockade against Defend), nobody was
  asked. One-player games were right.
* Now it stops for every battle with a person in it, as the original does
  (`moo3_net::battles::needed`).
* `PROTOCOL` is 40. No turn rule changed: older saves load, `PastRules` has
  nothing new.
* QA's section 196: the war ended by the original's own rule (a war lapses by
  chance once nothing has happened in it for some turns), with a SitRep line.

## Left

* The scheduler now comes up every turn that hostile empires share a star, in
  network games as in one-player ones. The original's code does the same.
* Not tried with two real clients. For QA, both copies on this build: load the
  turn-105 save of round 62, end the turn, and at Amoenta choose Assault Planet;
  then the bombardment, the landing and the captured planet's build queue, which
  section 195 could not reach.
* QA's section 198 (a gift is worded as an exchange, and has no accept or
  refuse) was not looked at.
