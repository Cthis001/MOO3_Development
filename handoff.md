# Handoff: who starts in the Orion Senate (row 8.5), 2026-12-25

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoffs before
([an orbital's details](docs/handoffs/orbital-details/handoff.md),
[a lost defence](docs/handoffs/lost-defence-sitrep/handoff.md),
[star names](docs/handoffs/star-names-lost-contact/handoff.md),
[stray marks in messages](docs/handoffs/diplomacy-stray-marks/handoff.md),
[a gift's answer](docs/handoffs/gift-message/handoff.md),
[battles called off](docs/handoffs/called-off-battles-network/handoff.md),
[the wheel](docs/handoffs/wheel-distance/handoff.md),
[first contact](docs/handoffs/first-contact/handoff.md)) still stand for what
they list under "Left", as do the older ones they name.

## What this thread did

Plan and outcome: [`docs/plans/senate-start.md`](docs/plans/senate-start.md).

* Whether the player starts in the Senate is a coin toss in the original, and
  the port tossed it the same way. QA's port game outside it was chance.
* The Ithkul never start in it in the original. The port let computer Ithkul
  in about half the time; now it does not.
* The number of bills on turns 2 to 12 shows no fault.
* Only new games change. `PROTOCOL` stays 41: each empire's start is in the
  save and the network's start message.

## Left

* The original draws the computer empires' races at random, the species used
  least first (`0x6c9410`). The port gives them out in a fixed order
  (`menu_game`), so every single-player game with eight computers has the same
  races. Not looked at further.
* On Windows a four-machine network game (`moo3-headless --seed 7 --turns 300
  --players 4`) ends now and then with "Overlapped I/O operation is in progress
  (os error 997)". Main does it too, in CI and on cthis's PC. Not looked into;
  a real network game might drop the same way.
