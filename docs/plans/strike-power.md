# Plan: how strong is the New Orions' strike? (rows 7.4, 9.13)

At turn 46 of the long game (`MOO3_RE/longrun`) the New Orions strike Jeloeriue's home. The original's bombardment killed
as many people as one of power 44,000 would in the port, whose strike had 26,897.

## Steps

1. Read the original's rule again: the power (`0x525c70`), its order (`0x637080`), the losses (`0x6bc420`).
2. Compare the three strikes the original's saves hold (turns 46, 60 and 68) with the port's, by a figure without dice: the
   food the planet's people need the turn after (`bio_food_needed`), which goes by the people left in each region.
3. Put right what differs, behind the next protocol, with a kept save.
4. Tests, `driver.sh parity`, the plan rows, the handoff, one pull request.

## Outcome (2026-12-29)

The old note compared two different strikes: which ships go is dice, so 26,897 was never the figure to reach. Three rules
did differ, and with them all three strikes come out as in the original, to the last digit:

| Turn | Planet | Food needed after, original | Port before | Port now |
|---|---|---|---|---|
| 46 | star 3, orbit 3 | 247,550 | other ships | 247,550 with five `Orion IF` (13 of 400 dice) |
| 60 | star 37, orbit 5 | 414,626 | a strike for each task force | 414,626 |
| 68 | star 17, orbit 4 | 460,147 | 493,582 | 460,147 |

* **Room (turn 68).** The losses are a share of `people / room`. The planet has caves (`spCave`, `MaxPop` +2) and a moon.
  The moon's share reads `MaxPop` from the asking empire's lists only (`0x6b1e30`); the port added the caves there too, so the
  planet had too much room and lost too few people.
* **One strike (turn 60).** The New Orions bombard once with the power of the whole side (`0x637080`). The port did it once for
  each task force, each cut to whole rounds by itself, and told each.
* **Empty racks (turn 46).** A missile rack adds its warhead only while it has missiles left (`+0x8`, one fewer at each
  launch). The five ships' anti-missile racks have one missile each, fired in the battle before; their torpedo racks have five.

The make-up at turn 46 is worked out from the losses, not read: the save does not say which ships struck.
A busy task force (`+0x75`) when battles are found: nothing to port. The flag marks one that has no ships left (`0x49a340`, `0x49a400`,
`0x49bb90`), so it brings none to a battle.
