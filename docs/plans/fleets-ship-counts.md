# Plan: ship counts, short words and routes on the FLEETS tab (row 7.14)

Goal: on `KLACKON_Turn_0200.gam` the FLEETS tab's System rows, Mission
words and routes read as the original's, and Pinell's Enemy Strength in the
combat scheduler is 19 again. QA: copy B, main 345925b.

What is known before the start:

| What | Port | Original |
|---|---|---|
| Achird, Enzu, Jobe, Solocka (ships / cost) | 18/91, 15/82, 9/38, 9/50 | 13/55, 11/53, 7/30, 7/42 |
| Pinell Enemy Strength | 37 | 19 |
| Mission words | cut: `LR Attac`, `SR Attac`, `Transpo` | whole |
| Route | `to Keoan` | `-> Keoan -> Pinell (3)`, `-> Pinell (2)` |
| Reserves row colour | same as the original (QA's correction) | |

1. **Trace** in `moo3.exe`: which ships a System line takes (`0x513f70`,
   `0x512e80`), the location text (`0x513560`, `0x514d50`) with its turns, how
   the Mission cell sets its words, and the strength's planet part
   (`0x471710`, planet slots `0x27c` and `0x280`).
2. **Measure** on the save: Pinell's orbital ships by planet, and the planet
   the computer's mission is to assault. The working idea: the original counts
   the target planet's orbitals, the port every orbital at the star.
3. **Fix**, each with a failing test first:
   * System lines leave out orbital ships, and a star with none but orbitals
     has no line;
   * a ship keeps the orbit of the planet it is at, from the save and from the
     planet that built it, and the strength counts the target planet's only;
   * the route text and its turns;
   * the Mission cell's words.
4. **Check** on the save: the four rows, the routes, Pinell; pictures before
   and after; fmt, clippy, all tests, one soak.
5. Write-ups in `ui-layouts.md` and `combat-and-columns.md`, the plan row,
   `handoff.md`; PR, merged once Windows and Linux are green.

Left for others: row spacing, the order of the two `10 I.F. Det` rows, and the
other rules that take a star's orbitals together (upkeep, bombardment).

## What the trace changed

* The working idea about Pinell was wrong: it has no orbital ships. The port's
  37 is two Trghugu task forces of 18 and the planet, the original's 19 one and
  the planet. The count is right; the port's military AI keeps one task force
  too many there after a load. It agreed at `e0a6f61`, so something since moved
  it. That is work for a thread of its own.
* Which planet an orbital ship is at, and the strength taking only the target
  planet's, were already in the section 9 work this is built on.
* Added on the way: the diplomacy exchange's MILITARY STRENGTH counted ships
  away on Antaran expeditions.
