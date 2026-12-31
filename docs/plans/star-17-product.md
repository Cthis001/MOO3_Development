# Plan: why does one star of `h2_1` make less in the original on turn 120? (row 7.4)

The original's next save has empire 5 at 12% less gross product than the port makes with any of 12 dice, all of it at star 17
([left over from the thread on leaders](computer-product.md)).

## Steps

1. **Is it still so?** Measure again on main with protocol 136, twelve dice, changed in the save before it loads.
2. **What differs at the star?** Print all its planets, forces and the empire's state before the turn, after it in the original and after it in the port.
3. **Chance, event or rule?** Find what lowers every planet of the star by a like share, and whether other stars and turns of the saves show the same.
4. With a rule: trace it, correct it as protocol 137 with the old one kept in `PastRules`, a line in `past-battles.txt` and `past-ruins.txt`, the older saves
   and `driver.sh parity`. Without: only the finding.
5. Plan row, handoff, one pull request.

## Outcome (2026-12-31)

**Chance: a spy wrecked one building. No rule differs, so nothing changed in the code.** Step 4's tests of older saves and `driver.sh parity` were not needed.

1. **Still so on protocol 136.** 52,428 in the original, 59,693 to 60,455 with twelve dice.
2. **What differs.** Star 17 is the empire's capital. All six planets have 10% less infrastructure than in the port, so they mine, farm and make less; the food and minerals they
   then lack follow from that. The seats of government are still there, but the Security building (`SecurBrd`) in the same government area is gone. It adds 1 to the area's capacity,
   and without it the area is a level lower, which is what the seats' effect on the whole star goes by.
3. **Who did it.** Empire 2 has one spy in empire 5. With 300 dice, buildings go only on turns when that spy is not caught, and the state the original's save has the
   spy in afterwards (in the field, luck 7, five turns) is one the port gives together with a lost building.

| 600 dice, one turn from turn 119 | Dice | Empire 5 makes |
|---|---|---|
| Original's next save | | 52,428 |
| Nothing lost | 302 | 59,268 to 61,094 |
| The Security building at the capital | 29 | 52,227 to 53,194 |
| The imperial seat | 23 | 52,906 to 53,874 |
| The system seat there | 22 | 54,564 to 55,912 |
| One of the other buildings | 224 | 58,425 to 61,414 |

Twelve dice miss something that comes in 29 of 600 more often than not (55%). Taking the building out of the save before the turn gives 52,122 to 52,487 with four dice.

**Are such losses as common?** Buildings gone from planets that kept their owner, 1,600 turns of 13 Easy games, two dice each:

| | Original | Port, a run |
|---|---|---|
| All | 1,192 | 1,148.5 (z 1.0) |
| Computers, in economy areas | 463 | 488.5 (z -1.0) |
| Computers' Security buildings | 56 | 66.5 (z -1.1) |
| Computers' system and imperial seats | 174 | 178.5 (z -0.2) |
| Computers' hydroponic farms | 196 | 159 (z 2.2) |

The farms are the largest difference of some 40 kinds, about what chance gives among so many. Looked into since: chance ([farm-losses.md](farm-losses.md)).

The probe, tables and scripts are in `MOO3_RE/star17`.
