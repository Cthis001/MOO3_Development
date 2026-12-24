# Handoff: the Exchange Items lists (row 8.4), 2026-12-24

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoffs before are
`git show 7e5f1bd:handoff.md` (original-save tests),
`git show 940d67d:handoff.md` (Planets tab filters and order buttons),
`git show 9925c4f:handoff.md` (research shares),
`git show d37e99c:handoff.md` (Regional Zoning),
`git show 1d001b0:handoff.md` (dragged scroll bar thumbs),
`git show 18385fa:handoff.md` (chance after a reload) and
`git show d360771:handoff.md` (Escape and the right button on drop-down
lists); what they and the ones they name left still stands.

## What this thread did

Plan: [`docs/plans/exchange-items-lists.md`](docs/plans/exchange-items-lists.md).
What the original does: `docs/reverse-engineering/diplomacy.md`, "The order of
the lists" and "The AI's side".

* SELECT ITEMS TO TRADE lists planets as the empire came to have them
  (`GameState::planet_order`) and technologies by id from the last letter back
  (`research::map_order`), and shows the other empire's planets whether seen
  or not, all but its capital.
* Computer empires draw items from the same lists, so a die can land on
  another item than before.
* How an offer is worded no longer changes a computer empire's answer: the
  original finds no column in `EmphasisModifiers` and `MissedByModifier`.

## What QA should check

The turn 200 KLACKON save, Exchange Items with the New Orions: both sides from
top to bottom, not only the first names, and the two Pronouncements lists,
whose order was traced but not held against the original's screen.

## Not done

* The sim's `research::map_key` still sorts schools, fields and technologies
  in an order the saves do not bear out (row 7.11): it reads each half of the
  id forwards. Research's spare points and what computer empires build go by
  it. `map_order` is the right one; changing over moves technologies'
  numbers, so orders and golden hashes need care.
* `sharing::hold` puts a system lost and won back at the end; the original
  keeps its old place, as `planet_order` does.
