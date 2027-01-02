# Handoff: orders on the turn auto-run ends (row 9.100), 2027-01-02

Plan and outcome: [`docs/plans/auto-run-last-turn-orders.md`](../../plans/auto-run-last-turn-orders.md).

## What this thread did

* QA found a tax and a war policy given on auto-run's last turn without effect until the
  turn after. It had read autosaves; on the screens both stood, and the finding is withdrawn.
  Tests of both versions, live and from that turn's autosave, lose none. No turn rule changed,
  no protocol used.
* Fixed in the client: on that turn a planet's tax rate or a design's obsolete mark put
  back to what it was before the computer's orders gave no order.

## What QA should check

1. Auto-run to turn 6. On turn 6 pick a planet whose tax rate the viceroy has just moved,
   and set it back to what it was on turn 5: turn 7 has it (a viceroy may then move it a
   little, as on any turn).
2. Judge by the screens. The state inside an autosave is the one before the last turn, so
   in turn 7's the computer still has the empire.

A planet's tax may still move by itself later: the viceroy's doing, in the original too.
The policy towards one empire (Rules of Engagement) goes to its default when the stance
with that empire changes, in the original too.
