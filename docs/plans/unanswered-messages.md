# Plan: diplomacy messages left unanswered (row 8.4)

QA, build 0847e87e, the original's `AutoSave_00068.gam`: a message from the Mochlamg is in the in-box on turn 68 in both games. After
END TURN with no answer one is there on turn 69 in the original, with a line in the SitRep, and none in the port, three runs of three.

1. Compare the messages in the original's saves of turns 68 and 69: one kept, or two?
2. Read what the original does with a message nobody answered: how long it lives, whether opening it, or not answering, does anything.
3. Play the save on in both games with other dice and count the messages.
4. Change the port only where it differs. Test, notes, handoff, merge on green.

## Outcome (2026-12-29)

No fault, and no rule changed. The two saves hold two messages: praise (kind 1) on turn 68, a trade offer (kind 29) on 69. The
rule is in [`diplomacy.md`](../reverse-engineering/diplomacy.md), "A proposal nobody answers", and the port had it already: an
offer lives one turn, opening it changes nothing, not answering costs nothing, and the sender may write again at once.

The save played on, nobody answering:

| | Original | Port |
|---|---|---|
| The Mochlamg write on turn 69 | 37 of 52 (71%): economic trade 24, research 13 | 139 of 180 (77%): 74, 63, a threat 2 |
| and on turn 70 | 6 of 23 | 5 of 60 |
| and on turn 71 | 2 of 23 | 1 of 60 |
| Offers left unanswered that were there again the turn after | 0 of 22 | 0 of 71 |

Where they had not written on turn 69 they did on 70 in 6 of 9 plays of the original and 4 of 10 of the port; after writing on 69,
in 0 of 14 and 1 of 50. The two games are equal within chance.

The port's play with the save's own dice is QA's run exactly: nothing on turn 69, a message on 70, nothing on 71. In the original's
autosaves, the 4 offers to the player with no answer, one of them in a network game, were gone in the next save. One offer opened in the original
and not answered was gone the turn after, too.
