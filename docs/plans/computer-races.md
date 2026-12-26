# Computer players' races in a new game

## Question

The original draws the computer players' races; the port gave them out in a
fixed order, so every single-player game with eight computers had the same
eight. Which races can come, can two computers share one, and what counts?

## Steps

1. Trace the draw: `0x6c9410`, its callers, the counts it reads and when they
   are cleared, and the network game's path (`0x4aab60`, `0x4c62d0`).
2. Set the rule against the empires in the original's own saves.
3. Port it as one function drawing from the game's seed, called where a game is
   set up (`menu_game` and the host's lobby), so saves and guests get the races
   themselves and nothing already saved changes.
4. Test: the rule, the lobby, a real game from the menu, old saves.
5. Write it up, update the plan and `handoff.md`, merge when Windows and Linux
   pass.

## Outcome (2026-12-25)

* The rule is in `docs/reverse-engineering/galaxy-generation.md`, "The computer
  players' races". In short: a species fewest empires have so far, then any of
  the races of those species, all at once.
* With eight computers and one player, all eight species are in the game and
  one of them comes twice. The original's saves show this, a LAN game's too.
* Ported as `moo3_sim::start::computer_races`. Only the set-up of a game calls
  it; a save and the network's start message hold each empire's race, so older
  saves load as before and `PROTOCOL` stays.
* `moo3-headless` still plays the first race of each species, so its runs and
  hashes compare with earlier builds.
