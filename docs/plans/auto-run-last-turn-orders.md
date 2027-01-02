# Plan: do orders given on the turn auto-run ends count? (row 9.100)

QA (2027-01-01, main 95dbe3c7, a game of 1.3): a tax and a war policy given on the turn
auto-run hands the empire back are shown, but are gone once the turn is played.

1. A test through the client's `Session`: auto-run to a turn, then a tax, a war policy, a
   task force order and a build queue change; what the next turn has. Original and 1.3, live
   and from that turn's autosave.
2. If they are lost: find where, in the client or in the turn.
3. Fix it there. A changed turn rule needs its own `PROTOCOL`; a fault of the client none.
4. If the computer only changes them again by design, write that down and change nothing.
5. Plan row, handoff with what QA should check, one pull request.

## Outcome (2027-01-02)

**In the tests no order is lost.** Empire, system and planet tax, war footing,
oppression, spending policy, a new task force and ships to build, given on auto-run's last
turn, are all there on the next one: in both versions, played on or gone on from that
turn's autosave (`orders_given_on_auto_runs_last_turn_stand` in
`crates/moo3-client/src/session.rs`, on moo3-data's made-up rules). No turn rule changed.

**The autosave is right** to have the computer in control on that turn: it is made as the
turn opens, before the empire changes hands, as the original's is. An autosave also holds the
state *before* the last turn, to open quickly. So a script that reads that state out of the
next turn's autosave sees the auto-run turn as it opened, without the orders given in it.
That is what QA had read: on the screens a tax and the war footing
both stood on the next turn, and the finding is withdrawn.

**Found on the way, and fixed** (the client alone, no protocol): on a turn the computer
ordered for first, a planet's tax rate or a design's obsolete mark that the player put back
was held against the game before the computer's orders, not against what they see. So
setting a rate the viceroy had just moved back to the old one gave no order, silently. The
original compares with the game on the screen (`0x578ba0`), where those orders are done.
