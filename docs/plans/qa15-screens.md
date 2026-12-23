# Plan: Empire, Personnel, Planets and Shipyards screen gaps (QA of 2026-12-23)

Source: QA of build und82 (e2a2a89) against the original, KLACKON turn 200
(port) and turn 203 (original). The original's screen settles any
disagreement with an earlier trace. The two saves are three turns apart, so
compare words, order and layout, not amounts. First check each gap still
stands on main (17d3fdc or later).

## Gaps

A. **Empire > Policies**
 1. Oppressometer: the Low and High lines are swapped. Original, top to
    bottom: "Low: Currently a setting of 3 or below is considered low for
    your empire." / "High: Currently a setting of 7 or above is considered
    high for your empire."
 2. "for you empire" on the Oppressometer and Labor High lines must read
    "your empire". The port shows the layout's own text; find where the
    original gets the corrected one.
 3. Government Type: SELECTED ITEM DETAILS is empty. For Hive: "Bioharvesting,
    Mining and Military production are very efficient in Hive societies, and
    Manufacturing is also quite effective. Recreation, however, is not a high
    priority." It must follow the government shown in the box.

B. **Personnel > Espionage**
 1. AGENTS IN THE FIELD lists only empires with an agent out; empty when none.
 2. LIST OF SPIES picks the first spy on opening and fills SELECTED AGENT
    INFORMATION, picture included.
 3. A stray blue square after "they can" in the spy description (likely a
    control character in the original's text; check the other texts too).

C. **Planets > Information**
 1. Order: the original starts with the player's own planets (Achird I to IV).
    Trace the sort it uses; do not just move owned rows up.
 2. Owned rows: "Controlled by:" / KLACKON / "Insectoid - Klackon" / "100% of
    population".
 3. Money: icon, then "10410 AU" in cyan with no comma.
 4. "Shipyard Capacity:" names the largest class ("Battle Cruiser").

D. **Shipyards > SHIP DESIGN**
 1. SELECTED ITEM INFORMATION filled for the item picked on opening
    ("Titanium / Cost: 10 AU / Armor Thickness: Light Armor / Armor Points:
    100 / Deflection Threshold: 1.31") and for any item picked after it.
 2. Capacity bar: a white strip for the free space (854 / 861).

E. **Shipyards > FLEETS**
 1. Mission labels in both lists: the original's short ones (Indirect, LR
    Attack, SR Attack, Pt. Def., Carrier, Colony, Recon, Transport); sizes
    Detach, Flot, Pack, Armada; ship size "B Cruiser".
 2. Red OBSOLETE over obsolete designs of a loaded original save. The port
    draws it already, so the flag is probably not read from the save.
 3. The six buttons enabled with a ship row picked, and working: they change
    scrap marks ("SCRAP: n"). Trace the order that scraps the marked ships
    and add it to the sim. If it cannot be traced, say so; do not enable
    buttons that do nothing.
 4. The Reserves row light blue, as the original's picked line.

## Steps

1. Reproduce each gap on main with `--load` of the turn-200 save and
   `--screenshot`; keep the before pictures.
2. Fix A, B, C, D, E in that order, one commit each, with a test per rule.
   Words come from the original's string tables, not typed in.
3. After pictures, set beside the original's captures.
4. `driver.sh check`. On the PC also the save tests, against main's result.
5. Update `docs/project-plan.md`, `ui-layouts.md`, and `original-bugs.md` if a
   fault of the original turns up; replace `handoff.md`.
6. One pull request. It is merged only after cthis agrees.
