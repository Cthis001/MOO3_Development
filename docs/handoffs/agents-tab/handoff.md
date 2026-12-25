# Handoff: the AGENTS IN THE FIELD tab (row 7.14), 2026-12-24

Status lives in [`docs/project-plan.md`](../../project-plan.md).

## What this thread did

Plan: [`docs/plans/agents-tab.md`](../../plans/agents-tab.md). Rule: `ui-layouts.md`,
"Personnel: leaders and spies", "The two tabs".

* AGENTS IN THE FIELD opens again after LIST OF SPIES. The page of LIST OF SPIES lies over
  both tabs and took their clicks (`Hud::personnel_hit`).
* Test: `the_spy_lists_page_leaves_its_tabs_clickable`, with a small layout made from the
  original's places, so it runs without the install.

## For the next QA

Not tried in the running game with the original's files. On the KLACKON turn 200 save: open
LIST OF SPIES, then AGENTS IN THE FIELD, a few times; then recall an agent.

## Left

From the same QA round, not done here:

* AGENT INSERTION and AGENTS IN THE FIELD: the emblems are half as large as the original's,
  the counts about 23 pixels too far left, and the cut-off sixth row is not drawn.
* Exchange Items: adding on one side greys ADD SELECTED on the other side in the original
  until an item is clicked there again.
