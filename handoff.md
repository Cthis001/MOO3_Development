# Handoff: the computer players' races (row 8.12), 2026-12-25

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoffs before
([attacks and relations](docs/handoffs/attacks-and-relations/handoff.md),
[scrolling panes](docs/handoffs/scroll-pane-heights/handoff.md),
[buildings by a cut code](docs/handoffs/building-tag-names/handoff.md),
[who starts in the Senate](docs/handoffs/senate-start/handoff.md),
[an orbital's details](docs/handoffs/orbital-details/handoff.md),
[a lost defence](docs/handoffs/lost-defence-sitrep/handoff.md),
[star names](docs/handoffs/star-names-lost-contact/handoff.md),
[stray marks in messages](docs/handoffs/diplomacy-stray-marks/handoff.md),
[a gift's answer](docs/handoffs/gift-message/handoff.md),
[battles called off](docs/handoffs/called-off-battles-network/handoff.md),
[the wheel](docs/handoffs/wheel-distance/handoff.md),
[first contact](docs/handoffs/first-contact/handoff.md)) still stand for what
they list under "Left", as do the older ones they name.

## What this thread did

Plan and outcome: [`docs/plans/computer-races.md`](docs/plans/computer-races.md).
The rule: [`galaxy-generation.md`](docs/reverse-engineering/galaxy-generation.md),
"The computer players' races".

* A new game draws the computer players' races as the original does
  (`0x6c9410`): among the species fewest empires have so far, the people's
  races counted. With eight computers all eight species are in the game and
  one comes twice. The Ithkul can come; the New Orions never.
* The draw is by the game's seed (`moo3_sim::start::computer_races`), made
  where a game is set up: `menu_game`, or the host's lobby in a network game.
* Saves and the network's start message hold the races, so older saves load as
  before and `PROTOCOL` did not need to change.

## Left

* `moo3-headless` still plays the first race of each species, on purpose: its
  runs and hashes compare with earlier builds. So its soaks never play the
  second and third races.
* On Windows a four-machine network game (`moo3-headless --seed 7 --turns 300
  --players 4`) ends now and then with "Overlapped I/O operation is in progress
  (os error 997)", on main too. Not looked into.
