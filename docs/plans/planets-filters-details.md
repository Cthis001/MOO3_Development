# Plan: the Planets tab's filters, details and order buttons (row 7.14, leftover)

Evidence: QA of the port beside the original, KLACKON turn 200.

## Gaps

* Revolt and Unrest listed only the viewer's planets, each by its own states.
  The original lists the same seven planets for both, four of them Kinokovi.
* Classification always read "- No Class"; Military had only the ground units.
* The three order buttons were active on every picked planet.

## What the original does

The rules with their addresses are in
[`ui-layouts.md`](../reverse-engineering/ui-layouts.md), "Filters, details and
order buttons". In short:

| Part | Where | Rule |
|---|---|---|
| Revolt, Unrest | `0x4ce5e2` | one test: worst unrest state 1 to 4, any holder, the planet as it is now |
| Uncontrolled, Owned Planets | `0x4ce599`, `0x4ce5b3` | the holder as it is now |
| Classification | `0x4cb8f0` | two lines, always |
| Military | `0x4cb5b0`, `0x6a3790`, `0x6ac5e0`, `0x6a1770` | bases, orbitals, ground units: three lines, always |
| Order buttons | `0x4cd6c0`, `0x4cbe50`, `0x693a30` | by the planet alone, never by a waiting ship |

## Steps

| Step | What | Done when |
|---|---|---|
| A | Tests: the filters for each unrest state and holder, a holder the viewer no longer sees, the buttons, and what QA saw on the turn-200 save | written |
| B | `planet_passes`, `planet_line`, `planet_bases` | tests pass |
| C | `planet_order_active`, used by the drawing and the clicks; `screen.rs` greys a value button by its place | tests pass |
| D | fmt, clippy, client tests with the install, screenshots | pictures in `MOO3_RE/planets_filters` |
| E | `ui-layouts.md`, `original-bugs.md` row 145, row 7.14, `handoff.md` | pushed |

## Left out

* The colony and outpost target lists (orders 66 to 71): another thread's.
  Until they are in, an active ship button with no idle ship does nothing.
* The pressed look of a button whose planet is already picked for it.
* The Economic details: tax rate 18 against 19, the Mil and Research shares,
  and the Econ AI box.

## Outcome (2026-12-24)

Steps A to E are done. On the turn-200 save the port agrees with everything QA
saw in the original: the seven planets under Revolt and Unrest in the same
order, the Classification and Military lines of Achird I to IV and Tegmine III,
and the three buttons on all 13 planets tried. No mismatch is left in these.
`details_and_buttons_match_the_original_on_the_turn_200_save` checks them when
the original is installed.

Not watched in the original, only traced: a planet in revolt (state 4), a
subjugated one (state 5), and the ship buttons on the Guardian's planet.
