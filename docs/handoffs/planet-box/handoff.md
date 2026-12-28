# Handoff: a planet picked in a space battle (row 8.1), 2026-12-28

Status lives in [`docs/project-plan.md`](../../project-plan.md).

## What this thread did

[Plan](../../plans/8.1-planet-box.md). Rules: "The panel" in
[`combat-and-columns.md`](../../reverse-engineering/combat-and-columns.md). Client and the recording of a
battle only: no turn rule, order, protocol or save change.

* **A planet's box** at Tania says 99 volleys and one missile, beam and fighter base to the end, as the
  original's. The bases were always there and fired; the box looked at the planet after the turn, when a
  beaten planet has lost them. The recording now keeps the bases and the volleys left.
* **One click** on a planet or task force in the field opens its box, as it is the only one picked.
* **The lines' titles** are the string table's: "Missile Volleys Remaining", not "Missile Status".
* **The planet's icon** was already right since PR 725, which is later than QA's build. Looked at with the
  graphics card and in software.

## Left

* **Titles on other screens.** A layout's text carries a string key beside its own words. The original shows
  the key's words; the port shows the layout's unless a screen fills them in. They differ here and may
  elsewhere. Comparing `MOO3_RE/layouts_values.txt` with the string table would list them all.
* With a planet and task forces picked, the original lists the planet first; the port does not.
* In QA's battle the original kept the planet in the list with an empty bar until the end; the port takes a
  lost planet off the list. Whether the original's counted as destroyed there was not looked into.

## Traps

* While a battle is watched the game's state is already past the turn. Anything a battle can change must
  come from the `Film`.
* Scripts are in `MOO3_RE/row_buttons`: `portbox.py` with `bx1.py` to `bx3.py` go to Tania and click the
  planet, `sz.py` sets the window's size.
