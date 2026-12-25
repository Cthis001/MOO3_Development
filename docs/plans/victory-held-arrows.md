# Plan: a click on the HISTORY graph, where the arrows lie, and buttons that repeat while held

Row 7.14 of [`project-plan.md`](../project-plan.md). QA compared the port with the original side by
side after [`victory-controls`](../handoffs/victory-controls/handoff.md) and found three differences.
Client only: no turn rule, order, protocol or save change.

## 1 and 2. The graph's turn and the arrows' place

One cause. The original puts the department screens' 788 by 524 panel at (6, 25). The port has it at
(7, 26), so everything on seven screens is a pixel right and a pixel low: a click on the first pixel
of a turn gives the turn before it, and an arrow's edge is a pixel off.

1. `main_screen::screen_origin` puts every such panel at (6, 25), whatever corner its layout says.
   Ship Design's layout already says (6, 25) and stays.
2. Tests: where each screen's root lands; the Scale Y-axis arrow at (391, 499); QA's four points on
   the graph.
3. Correct `ui-layouts.md`. That a click cannot pick the newest turn stands: seen in the original.

## 3. Buttons that repeat while held

What the original repeats goes by the button's class, and for one class by its layout record.

1. One module, `held.rs`: the waits, and one clock that says how many steps are due. The research
   and spending sliders, the planet's funding sliders and the WEAPONS counts use it and keep their
   behaviour.
2. The painter notes every repeating button it lays out (class, waits, place), as it notes what can
   be clicked. So a screen drawn later has it without more code.
3. A press on one is remembered. Each step due is the same click again, at the pointer's present
   place and with the present keys, through the same path as a press.
4. A track stands still while the pointer is off it. An arrow goes on, as was then seen in the
   original. Both end for good when the button is let go, or the screen, turn or front changes, or a
   note, dialog or list comes up.
5. A repeated tax or funding step must replace its order, not add one.
6. Tests per behaviour, then a real window: a held button on each screen that repeats, and one that
   must not.

## Finish

`ui-layouts.md` (classes, waits, list of controls), the plan row, both handoffs; fmt, clippy, the
full suite once.
