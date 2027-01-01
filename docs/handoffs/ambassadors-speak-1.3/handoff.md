# Handoff: ambassadors speak properly in 1.3, the words (row 10.19), 2027-01-01

Status lives in [`docs/project-plan.md`](../../project-plan.md).

## What this thread did

[Plan and every wording](../../plans/ambassadors-speak-1.3.md). Bugs 103, 115, 116, 117 and 177; no rule, save or protocol changed.

* A game of 1.3 takes its speeches from `ambassador_v13.rs` in the client: the original's sheets and dice, with our own lines from
  `ambassador_words.txt` where the sheets have none or a wrong one. A game of the original still goes through `ambassador.rs`.
* The list of answers is headed RESPOND WITH THE FOLLOWING, the list of new messages OFFER THE FOLLOWING.
* A gift, a demand and an exchange name what changes hands. A peace offer names its cycles of peace, when it has any.

## For QA

Start a new game of version 1.3, meet an empire, and open DIPLOMACY.

1. NEW MESSAGE: the list is headed OFFER THE FOLLOWING. VIEW INCOMING: RESPOND WITH THE FOLLOWING.
2. Read each message that comes in. None may have a gap, a stop after a colon or a space, two stops, or a `%`.
3. A gift says it is a gift and names it. It never asks "Will you agree to this?".
4. Close a message and open it again: it reads the same. In a network game a message's words stay the same after a rejoin too.
5. Load a game of the original version: the heading still shows both halves, and the words are as before.

## Left

* Bug 178, the rest of row 10.19: a gift is still handed over whatever the answer. The words of the answers are ready for the rule.
* Rows for leader codes 11, 13 and 14 stay unused: nothing shows what they stand for.
* A surrender's tribute is rolled only when it is accepted, so the offer cannot name it.

Seen on the way, not changed:

* A Senate bill's text begins "CLOSING:".
* The SitRep says "A Imperial Seat of Government building on Home Rock was destroyed".

## Traps

* The plan's table is made from `ambassador_words.txt`. Change a wording in both.
* `real_sheets_read_well` needs `MOO3_INSTALL_DIR`, so GitHub skips it: run it here after any change of wording.
