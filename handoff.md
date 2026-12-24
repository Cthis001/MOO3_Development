# Handoff: the Spies screen, 2026-12-24

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoffs before:
`git show 66ad965:handoff.md` (saved troops, row 8.1, with PRs 509 to 515) and
`git show 7375793:handoff.md` (section 9 discovery, PR 508, with its list of older ones).

## What this thread did

Row 9.90, plan [`docs/plans/spies-screen.md`](docs/plans/spies-screen.md), from QA copy B's
round 4 (`VERIFICATION_B-20261224T064500.md`, section 17).

* Spies' names: a comment on `SpyNames.txt`'s heading line is row 0 in the original, so every
  name was one row off. `SpyRules::name_texts` holds the sheet's own names, "No Name" first.
  Reports about spies and links to them use the same names.
* Cloak, dagger, luck and loyalty are shown with the empire's modifiers
  (`GameState::spy_figures`), as the turn's dice already read them.
* AGENT INSERTION lists every empire met, the New Orions too.
* A recruit taken on this turn shows its price without `SpyCost`, and its time with `SpyTime`
  (`GameState::spy_recruit`). The treasury still pays the price with `SpyCost`.

A new spy's name is now rolled from 1,087 rows, not 1,086, so games with the original's rules
differ from earlier builds from the first new spy on.

## Not done

* `ForeignRelations.txt`: `EmphasisModifiers` and `MissedByModifier` also have text on their
  heading line (`BaseValue`, `CRmult`). `Table::text_after_row_headings` marks such tables. The
  original may read these two one row off as well, which would change how diplomatic replies
  move relations. Not traced.
* For QA: agents working in another empire, RECALL AGENTS, and the original's price for a new
  recruit at turn 200 were not seen side by side (no save has them, or its line is full).
