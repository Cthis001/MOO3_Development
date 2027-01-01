# Plan: the Planets list's ticks, and the bars of empty lists (row 7.14, leftover)

Evidence: QA opened the original's own saves (turns 3, 14 and 217) in both
programs and played no turn.

## Gaps

* The original showed the Planets list with "Owned Planets" ticked, the port without.
* A list with nothing in it, or a text pane with nothing picked, had a bar with lit arrows in the port.
  The original greys them, or shows no bar.

## What the original does

The rules with their addresses are in [`ui-layouts.md`](../reverse-engineering/ui-layouts.md),
"Filters, details and order buttons" and "Lists that scroll by pixels".

| Part | Where | Rule |
|---|---|---|
| The ticks | `0x4b2d70`, `0x4c8020` | made once, with none ticked, as the program starts; only a click changes them; no save, load or new game does |
| A bar with nothing to scroll | `0x706c10` | no thumb; grey arrows, or no bar where the thumb's flags have `0x40`; an empty list is one that fits |

## Steps

| Step | What | Done when |
|---|---|---|
| A | Read both rules in the exe, and watch them in the running original | written down |
| B | `screen.rs`: one rule for every box with an `SCRRHOOK`, also one the view says nothing about | small test passes |
| C | Take out what screens did on their own: Personnel's lit arrows, `View::bare` and `View::greyed`, the bombardment report's second drawing | compiles |
| D | A network game keeps the Planets screen's ticks and boxes as any other game does | small test passes |
| E | Pictures of the port beside the original's on T14 | no difference in a bar |
| F | `ui-layouts.md`, row 7.14, `handoff.md` | pushed |

## Left out

* Planets, FLEETS, the Combat Scheduler and End Game scroll by whole lines (`SDYNHOOK`) and had it right.
