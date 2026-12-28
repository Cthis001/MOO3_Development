# Plan: AUTO-BUILD over the hull's capacity (part of row 8.7)

cthis, from play: "In shipyards the auto-build function will build a configuration
that is invalid (over capacity)".

## Found

Every size, class and mission was tried with the Stealth box off and on, from a full
design on the largest hull, in one game at turns 1, 40, 100, 180 and 260, and AUTO-BUILD
alone on 400 made-up sets of technologies and on all of them.

| Case | The port | The original (`0x504480`, `0x5179a0`) |
|---|---|---|
| Stealth off, armed mission | fits | fits |
| Stealth off, Planet Destroyer without its weapon | kept the design that was there: over capacity on a smaller size | the hull with engine, armour and shields, which fits |
| Stealth off, colony pod and the like too large for the size | takes the smallest hull that holds it (`0x506130`), as the computers do | puts it in anyway: over capacity |
| Stealth on, the same | puts it in anyway: over capacity | the same |

`0x504480` adds a pod that is too large and then answers "failed". `0x5179a0` does not
look at the answer, so the design shows. CONFIRM DESIGN refuses it. (Read from the code.)

## Done

1. AUTO-BUILD that stops short shows the design as far as it got, never the one before
   (`designer::person_design`). "No design fits these choices", the port's own words, are
   gone.
2. The original's overfilling is bug 185 in [original-bugs.md](../original-bugs.md).
   cthis chose to correct it (2026-12-26): with the Stealth box ticked too, AUTO-BUILD
   goes from the size picked up to the first hull that holds the pod and a stealth part,
   at a tenth of the engine's speed as the unticked one does (`designer::person_design`).
   Since 2026-12-28 the engine is as fast as the room left allows
   ([auto-build-speed.md](auto-build-speed.md)).
3. The size box names the hull the design is on.
4. With the Stealth box ticked and no ECM known, the original stops before the mission's
   part or weapons, on all ten missions (bug 196). cthis chose to correct it, first for
   colony ships and then for the other nine (2026-12-27): the design is made as with the
   box unticked.
   (The weapon that destroys planets is still too large for the smaller hulls, ticked or not.)

## Checks

`auto_build_without_the_weapon_drops_the_old_parts`, on every size and class, and
`auto_build_moves_up_to_a_hull_that_fits`, on every size, class and mission of a new
game, ticked and not; `real_ships_keep_their_parts_without_ecm`, the same without
any ECM part. The
computers' designs (`auto_design`) are untouched, so there is no new protocol number.
