# The AGENTS IN THE FIELD tab opens again

Source: QA copy B, round 17 (2026-12-24, section 89), port f59d17b, KLACKON turn 200.
Row 7.14.

## What is wrong, and why

Once LIST OF SPIES has been opened, a click on AGENTS IN THE FIELD does nothing until the
port is restarted. The two tabs (`espRApAF`, `espRApLS`) are not part of either page: they
lie beside the slot `espApDst` the pages go in. A page's rect starts 20 pixels above the
slot, so it lies over the tabs. `Hud::personnel_hit` gave the topmost panel every click
inside its rect, so LIST OF SPIES swallowed those on the tabs. The pick lasts as long as the
program, hence the restart.

## Steps

1. A failing test with the original's places for the tabs, the slot and the page.
2. The fix: where LIST OF SPIES has nothing to press, the tab under it takes the click. All
   else inside a panel still stops there.
3. Notes (`ui-layouts.md`), plan row, `docs/handoffs/agents-tab/handoff.md`, PR, merge once
   Windows and Linux pass.
