# Handoff: turn rules go by the value a planet's last turn left (row 7.4), 2027-01-01

## What this thread did

[Every use in the original, the figures and the checks](../../plans/kept-planet-value.md). Network protocol 160 (`PastRules::worth_anew` is the rule before).

* The original works a planet's value out once, in the planet's turn, and keeps it (planet `+0x168`). Seven turn rules of the port
  worked it out anew when they asked: garrisons, which threatened system is defended first, planets in exchanges, where a lost capital moves, the
  grants to planets, forced labour and the war loss for a planet. They read the one kept now (`planet_value::Valuer::kept`).
  A planet destroyed is worth 0 from then on.
* **The original's saves bear it out for the grants:** in `driver.sh parity` the grant a planet got matches more often in all three
  late sets, by about the same number with each of three sets of dice (+34 of 1,284, +33 of 6,660, +11 of 1,610), and the money planets hold with it.
* **Whole games** do not come out differently: 12 seeds to turn 120, wars, captures, planets and empires left within chance.
* **Version 1.3 goes by it too**, with its fully built areas (protocol 158). Of the rules for fair trades (159) only the planet value they read has changed.
  Over 24 games empires lost no more by trading than by 159's rule (the most was 10,681 AU, against 25,374), and no planet was swapped at a stale value.

## Left, as leads

* **The chance that a conqueror captures a technology** (`0x595cfd`) goes by a value worked out anew after the battle (`0x595cec`), whose dead
  garrison no longer counts. The port's (`ground.rs`) is from before it, up to 30 points of 1,000 more. Not measured, not changed.
* **A system that changes hands**: the original keeps the sum its last turn made until the next one (system slot 111), and the defence order reads it. The port adds up
  the kept values of the planets the empire has now.
* **A capital's move and forced labour rest on the code alone.** Neither came up in the games measured. For garrisons, exchanges, the defence order and war
  losses the original's saves could not tell the two rules apart.
* What [the thread on the classifications](../planet-classifications/handoff.md) and those before it list under "Left" stands, but for the other
  readers of the kept value, which are done here.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* **The newest entry of `PastRules::ALL` is not always the rule a test means.** Tests that took "the last build" had to ask for the build
  before their own rule (`full_areas.rs`, `saves.rs`).
* **Parity twice more with other dice** (`MOO3_PARITY_DICE_FROM=100`, 200) tells a small gain from luck in two minutes. Compare with the same dice on main.
