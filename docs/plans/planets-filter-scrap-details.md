# Plan: No Enemy Presence, a picked planet a filter hides, and SCRAP ITEM's details

Row 7.14 of [`project-plan.md`](../project-plan.md): three differences QA saw on build 4ae1cd87 (KLACKON,
turn 215). Client only: no turn rule, order, protocol or save change.

| What | The original | The port |
|---|---|---|
| No Enemy Presence | Flag 1 (`0x4c8050`), asked by `0x4c7d30`: a planet goes if any other empire has a system at its star (one for its planets, its outposts or its people there) or a task force waiting at it. War, treaties and scans are not asked | Dropped only stars where an empire at war had a task force |
| Within Borders (found by the counts below) | Also a star where the empire has only an outpost or people, or whose lanes all lead to its own systems (`0x4ce398`) | Only stars where it holds a planet: 45 planets, not 46 |
| A picked planet the filter hides | Let go (`0x4c881b`); the list keeps its place, no further than its new end. A picked planet that stays is brought just into view (`0x705260`) | Kept the hidden planet picked, with its order buttons lit |
| SELECTED ITEM DETAILS after SCRAP ITEM | Stay, with the button greyed as SCRAP ITEM: only a pick writes there (`0x5754b0`) | Cleared, and the button read BUILD ITEM |

Measured in a running copy of the original on the turn-200 KLACKON save, its list read from memory. QA's "back to
the top" is a picked planet that stands first in the new list, or a list that was short or empty in between: a
hidden planet does not send the list to the top.

## Steps

1. `settling::others_at` and `within_borders`, used by `planet_passes`.
2. `Hud::planets_again` lets a hidden planet go.
3. The planet screen keeps the scrapped entry's details until something else is picked.
4. Tests with the original's own counts and places; `ui-layouts.md`, the plan row, the handoff.
