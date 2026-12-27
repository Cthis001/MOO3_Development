# Plan: visiting scouts get away (rows 9.68 and 8.1)

QA (2026-12-27): the scouts that visit Onnahee in `recur81_AutoSave_00030` and `00035`, ceded, end
as VICTORY and 0/1 in the original, 10 of 10. The port, build 7a10c4e, showed 1/1 in 2 of 5. But the
original's own next autosaves have both scouts alive.

## Steps

1. Play the two battles in a copy of the original with QA's clicks, and read the autosave it writes.
2. Count how often the scout is alive with other dice (the three seeds in the save's `GAMMGRSV` record).
3. The same in the port; if they differ, read the original's battle from its memory and compare.
4. Correct what differs, keep the old rule for older saves, tests, notes, one pull request.

## Outcome (2026-12-27)

* **"0/1" is not "destroyed".** The original counts the ships again after the battle and leaves out a
  task force that got away (`0x471710`, `+0x2c`). With QA's clicks the row says 0/1 and the save after
  it has the scout alive. The port counted a ship that fled as still there; now it does not.
* **Scouts nearly always get away.** In 22 games with other dice (11 from each save), 21 scouts lived.
  In the port 125 of 200.
* **Why.** A planet's system ships line up last in the original, after the task forces (`0x46bf70`,
  then `0x46bd90`), so at Onnahee they start 7200 to the side. The port put them first, opposite the
  scout. Network protocol 67; earlier saves go by `PastRules::system_ships_first`.
* Now 351 of 400 dice get away in the port, which 21 of 22 cannot be told from.

Against the original's saves (`battle_compare`, 8 dice, the rules before in brackets): of the long
game's 1493 battle stars ships match at 1106 (1106), survivors at 1271 (1266) and bases at 1397
(1397); of `saves_install_2026-12-23`'s 243 at 98 (97), 180 (180) and 229 (229). The parity floors pass.
