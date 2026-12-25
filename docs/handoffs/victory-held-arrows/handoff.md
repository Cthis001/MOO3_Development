# Handoff: clicks a pixel off, and arrows that go on while held (row 7.14), 2026-12-25

Status lives in [`docs/project-plan.md`](../../project-plan.md).
Plan: [`docs/plans/victory-held-arrows.md`](../../plans/victory-held-arrows.md).
Client only: no turn rule, order, protocol or save change.

## What this thread did

* **HISTORY graph and arrow edges.** One cause: seven of the eight department screens were drawn a
  pixel too far right and down. All eight now lie at (6, 25), as the original's. The claim that a click
  on the graph cannot pick the newest turn was checked in the original and stands.
  Rule: [`ui-layouts.md`](../../reverse-engineering/ui-layouts.md), "Where the departments' panels lie".
* **Held buttons.** Every scroll bar's arrows and track, and every arrow of the class
  `tSpinnerCallBackButtonInt32`, go on while held, with the waits of the original (`moo3_client::held`).
  Nothing else does. The research, spending and funding sliders and the WEAPONS counts, which held
  before, use the same clock.
  Rule: same page, "Buttons held down".
* **Tax orders.** A tax rate moved many times in a turn is one order with the last value.

## What was seen, and what was only read

In the original (my own copy, KLACKON turn 200, posted clicks):

* The graph's points 300, 420, 500, 700, 741 give turns 111, 135, 151, 191, 199.
* The Scale Y-axis up arrow answers from x 391 and y 499.
* Held: Scale Y-axis, the planet's tax on the large and the small panel, the graph's foot arrow, the
  PLANETS list's arrow and track, each also with the pointer moved off and back.

Only read in its code: the waits of Options' alarm, New Game's numbers, Finance's tax and the research
sliders, and that a drop-down's track is the same thumb.

In the port, in a real window with the original's files, every repeating control on these was held and
went on: Research, Matrix, Finance's Tax Levels, Empire's Labor and Oppressometer, a drop-down's
track, PLANETS, FLEETS, HISTORY, the planet's economics (large and small panel) and build list, a
system's FORCES, SitRep, Encyclopedia, Options, Load Game, Race Picks, Choose Race, New Game.
The WEAPONS counts hold as they did.
Held and acted once: END TURN, Deploy Expedition, CLOSE, Show Grid.
Not held in a window: Personnel, Senate, chat and other lists too short to scroll in this save. They
are drawn and noted by the same code.

Pictures and scripts: `MOO3_RE/victory-held-arrows`.

## Left

* The research, spending and funding arrows stand still while the pointer is off them. In the original
  any arrow of their class goes on until the button is let go. Left as they were on purpose.
* An arrow's click area in the original takes one pixel past its right and lower edge; the port's does
  not.
