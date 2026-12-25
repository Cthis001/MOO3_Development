# Handoff: research points expected next turn (row 7.14)

Plan and evidence: [`research-estimate-attacks.md`](../../plans/research-estimate-attacks.md).

## Done (2026-12-24)

* The turn-200 save opens at **7,931** as the original's (7,925 before). The
  estimate was right; two governors set other spending shares.
* `governor_pick` offers only areas the original does (`0x665b60`,
  `zoning::offered`): places planned and not built count against a region.
* A system's main planet (`ai::main_planet`) is the one its tax goes to, the
  same field in the original (system `+0x1c`). Every system seat in the five save
  sets stands on it (606, counted per save, in the four without the install's). A finished system seat moves it (`system::set_main`).
* Tests without the install: `areas_are_offered_while_one_can_be_placed`,
  `the_first_planet_gained_is_the_main_one`. With it:
  `turn_200_expects_the_originals_research`, `seats_stand_on_the_main_planet`.
* No golden hash changed.

## What QA should check

On the turn-200 save, freshly loaded: research points expected next turn 7,931;
Research Points (not Test Tubes) 74 on Achird VI and 117 on Bleoberis I.

## Left

* One planet (star 10, orbit 4) hangs on a random draw: 7,940 on some seeds.
* When a seat moves the main planet, the original takes the old one's system
  seat and `System` buildings for their cost (planet slot 320, `0x6a53e0`).
  Not ported.
* In the spending split the original rounds the cost of one terraforming step
  up (`0x64c910`, by `0x6f3bb0`); the port cuts it. No effect on this figure.
* The empire's available money (`0x677d10`, slot 208's part) also takes off a
  research share at `+0x678` the port does not have. Its saved value was not
  read.
* QA's 7,893 after clicks on a school's share did not come back in build
  5684954: six clicks up, three down and reopening the screen left 7,925.
