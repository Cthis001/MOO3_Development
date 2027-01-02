# Plan: walk through the original's bugs (section 10)

cthis asked (2026-12-31) to go through the original's bugs one by one and choose what version 1.3 fixes. This
thread only asks and records. Each accepted fix gets its own plan row and thread. Fixes belong to the 1.3 rules;
the original version keeps its behaviour.

## Steps

1. Sort the open bugs in [`original-bugs.md`](../original-bugs.md), what a player notices most first. Bugs with one
   cause or one fix are one stop.
2. Bring one stop at a time to cthis: what goes wrong, what a fix changes in play, a recommendation, and the
   choices fix in 1.3, leave as the original, or later.
3. Record each answer in the table below, in `original-bugs.md` and, when accepted, as a row in section 10 of the
   [project plan](../project-plan.md). Merge every few stops.
4. Offer what nobody would notice in play together at the end. Then write the handoff.

## Left out

* Not bugs, or withdrawn: 19, 24, 59, 90, 229.
* Already corrected or not kept: 36 (in part), 44, 66, 84, 104, 122, 133, 136, 156, 157, 185, 196, 205, 213, 217, 222,
  and the entries under "Fixed rather than kept" that say so.

## Order and decisions

Numbers are rows of `original-bugs.md`; words in quotes are entries without a number, further down that file.

| Stop | Bugs | Decision |
|---|---|---|
| 1. Senate laws do nothing | 125, 97 | **Fix in 1.3** (2026-12-31), plan row 10.2 |
| 2. Tribute never arrives (that it grows every turn was the port's own fault, corrected 2027-01-01) | 92, 93 | **Fix in 1.3** (2026-12-31), plan row 10.7 |
| 3. Sensors, ECM and cloaks do nothing in battle | "Sensors, ECM and cloaks" | **Fix in 1.3** (2026-12-31), plan row 10.8 |
| 4. A battle called off costs a side its planet | 108, 220 | **Fix both in 1.3** (2026-12-31), plan row 10.9 |
| 5. Computers never ask whether a swap is fair | 60 (second), 58, 61, 62, 64, 65 | **Fix all in 1.3** (2026-12-31), plan row 10.10 |
| 6. Missile and fighter fleets run away | 34, 33, 32, 77 | **Fix all in 1.3** (2026-12-31), plan row 10.11 |
| 7. Spy missions that do nothing | 23, 224 | **Fix all in 1.3** (2026-12-31), plan row 10.12 |
| 8. An empire short of money scraps its fleet | 30 | **Fix in 1.3** (2026-12-31), plan row 10.13 |
| 9. The ground battle's intensity is ignored | 67, 218 | **Fix both in 1.3** (2026-12-31), plan row 10.14 |
| 10. Ground combat race picks do nothing | 56 | **Fix in 1.3** (2026-12-31), plan row 10.15 |
| 11. Nuclear, biological and chemical weapons anger nobody | 68 | **Fix in 1.3** (2026-12-31), by the people living on the planet (2027-01-01), plan row 10.16, done |
| 12. Unrest from taxes counts twice | 45 | **A curve in 1.3, after a trial** (2026-12-31), plan row 10.17 |
| 13. Military spending and unrest | 6 | chosen for 1.3 on 2026-12-22 (10.4) |
| 14. Research screen figures | "TURNS REMAINING", "The top bar's forecast", 144 | **Fix all in 1.3** (2026-12-31), plan row 10.18 |
| 15. What ambassadors say, gifts | 115, 116, 117, 177, 178, 103 | **Fix all in 1.3** (2026-12-31), plan row 10.19 |
| 16. Demanding is free | 57, "How an offer is worded" | **Fix both in 1.3** (2026-12-31), plan row 10.20 |
| 17. Embargoes, sanctions and open borders | 63, 98, 99, 184 | **Fix all in 1.3** (2026-12-31), plan row 10.21 |
| 18. How computers choose enemies | 26, 95, 126, 226, 147 | **Fix all in 1.3, people treated like computers** (2026-12-31), plan row 10.22 |
| 19. Ground battle radio and report | 73, 74, 75, 190, 191, 192, 134 | **Fix all in 1.3** (2026-12-31), plan row 10.23 |
| 20. Screens that give away what is hidden | 118, 152, "The rings of the star system screen", "Exchange Items lists planets" | **Fix all in 1.3** (2026-12-31), plan row 10.24, done |
| 21. Where people settle and move | 227, 37, 38, 39, 40, 41, 42 | **Fix all but the New Orions (40)** (2026-12-31), plan row 10.25 |
| 22. Colony ships miscounted | 31, 43, 153, 154, 155, "Colony ships shun a planet" | **Fix all in 1.3** (2026-12-31), plan row 10.26 |
| 23. Expeditions from a black hole are lost | 163 | **Fix in 1.3** (2026-12-31), plan row 10.27 |
| 24. Spies: escape, checks, scandals, refunds | 25, 88, 164, 225, "A spy taken out of training" | **Fix all in 1.3** (2026-12-31), plan row 10.28 |
| 25. Militia gear, dead transports, allies' troops | 186, 198, 107, 106, 179, 69, 146 | **Fix all in 1.3** (2026-12-31), plan row 10.29 |
| 26. Spaceport trade | 52, 53, 54, 55 | **Fix all in 1.3** (2026-12-31), plan row 10.30 |
| 27. Dead or half-taken planets | 214, 219, 168, 167, 231 | **Fix all in 1.3** (2026-12-31), plan row 10.31 |
| 28. Breakaway empires lose their technology | 130 | **Fix in 1.3** (2026-12-31), plan row 10.32 |
| 29. Nebulae do nothing | 85 | **Slower growth and no shields in 1.3** (2026-12-31), plan row 10.33 |
| 30. Reports never shown, filters | 22, 51, 89, 94, 105, 127 | **Fix all in 1.3** (2026-12-31), plan row 10.34, done |
| 31a. Space battle rules | 72, 76, 86, 207, "Every task force starts", "Fighters now and then", "Some shadows", "The first ways" | **Fix all in 1.3** (2026-12-31), plan row 10.35 |
| 31b. How space battles look | 102, 201, "Planets stand on their heads", "A notch of the wheel", "The shots seen" | **Fix all in 1.3** (2026-12-31), plan row 10.36 |
| 32. Military AI | 27, 101, 209, 159, 161, 193, 221, 228, 232 | **Fix all in 1.3** (2026-12-31), plan rows 10.5 and 10.37 |
| 33. Governors, advisers and research goals | 12, 28, 29, 46, 47, 48, 49, 50, 78, 110, 160, 162, 195 | **Fix all in 1.3** (2026-12-31), plan row 10.38 |
| 34. Powers and natives counted wrong | 35, 109 | **Fix both in 1.3** (2026-12-31), plan row 10.39 |
| 35. Galaxy map | 199, 202, 203, 204, "A new task force is not on the star map" | **Fix all in 1.3** (2026-12-31), plan row 10.40 (done) |
| 36. Task force screen | 111, 112, 113, 114, 119, 165 | **Fix all in 1.3** (2026-12-31), plan row 10.41, all but 165 done |
| 37. Ship Design screen | 91, 137 to 141, 169 to 174, 182, 187 to 189, 208, 210 to 212 | **Fix all in 1.3** (2026-12-31), plan row 10.42 |
| 38. Planet and system screens | 148, 149, 150, 151, 166, 175, 180, 181, 194, 223, "Opening a planet's screen again", "A click on the star system screen's", "A press on the scroll track" | **Fix all in 1.3** (2026-12-31), plan row 10.43 |
| 39. Planets list | 142, 145 | **Fix all in 1.3** (2026-12-31), plan row 10.43 |
| 40. Saves and multiplayer setup | 14, 200, 215, 216, 230, "REFRESH SERVERS", "An address cannot be typed" | **Fix all in 1.3** (2026-12-31), plan row 10.44 (done) |
| 41. Victory screen | 121, "The arrows of a sideways", "A click on the HISTORY", "The end screen's HISTORY" | **Fix all in 1.3** (2026-12-31), plan row 10.45 |
| 42. Keys, notes and clock | 79, 87, 135, 143, 183, "The `m` key", "Escape can stop", "`c` pressed", "`h`, `s`, `f`", "Ctrl+S" | **Fix all in 1.3** (2026-12-31), plan row 10.45 |
| 43. Personnel and scheduler lists | 120, 158, 176, 197, 206 | **Fix all in 1.3** (2026-12-31), plan row 10.45 |
| 44. Small money and building figures | 7, 13, 60 (first), 80, 81, 82, 83, 123, 128, 129, 131, 132, 1, 3, 4, 9 | **Fix all in 1.3** (2026-12-31), plan row 10.46 |
| 45. City overlay on planets | 96 | left out for now on 2026-12-22 (10.1) |
| 46. Buildings that stop working | 100 | "do nothing now" on 2026-12-22 (10.3) |
| 47. Too small to notice, together | 2, 5, 8, 10, 11, 15, 16, 17, 18, 20, 21, 70, 71, "I am at war with", "A comment beside a heading", "How bright a tinted", "The treasury flashes" | **Fix all in 1.3** (2026-12-31), plan rows 10.47 and 10.48 (16) |

All 47 stops are decided (2026-12-31).

## Order to build them in

A suggestion, one thread a row unless it says otherwise. Every rule asks the game's edition, never the player's
setting ([how](../decisions/save-format.md#the-games-version)).

1. **Clear rules, no balance question:** 10.2 with the law texts of 10.34, 10.7, 10.9, 10.14, 10.15, 10.18, 10.27, 10.31, 10.32.
2. **Diplomacy and spies:** 10.10, 10.20, 10.21, 10.16, 10.19; then 10.12 with 10.28.
3. **Space battles:** 10.6, 10.8, 10.11, 10.35, 10.33, then their balance once, together; 10.36 last.
4. **Ground:** 10.29, 10.23.
5. **Economy, each with trial games:** first one tool that plays the same seeds with and without a rule and compares revolts,
   treasuries, production, population, technology and empires left. Then 10.17 (cthis sees its figures before it goes in),
   10.4, 10.30, 10.38, 10.25, 10.46.
6. **Computers:** 10.39 before 10.22; 10.5 with 10.37; 10.26. Count the wars and compare how well computers do.
7. **Screens:** 10.24, the rest of 10.34, 10.40 to 10.45.
8. **New galaxies and the rest:** 10.47. 10.48 needs a design cthis has seen.
