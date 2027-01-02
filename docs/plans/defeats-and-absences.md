# Plan: defeats and absences in network games (row 4.24)

QA, two windows, version 1.3, build 6dc87c91 (2027-01-02, r168).

1. One player lost their last planet. The winner read "Network connection lost." and "... has disconnected".
2. A player was away for one turn. The computer took their treasury from 2,017 AU to -435.

## Steps

1. Find in the code who says the two lines, and when. Make a fall and a lost connection two different things, with tests.
2. Read QA's saves of turns 89 to 93 and add up where the money went. Compare with the original's rules and with auto-run.
3. Fix what is ours. What is the original's stays in Original games; write down what 1.3 could do.

## 1. A player's empire falls

**In the original** (read from the code). The fallen player leaves the network game as the end screen comes up (`0x4b9970`). If they were a guest, the
others get the line of any lost player, "has disconnected. Empire is reverting to AI control." (`0x4c6ac0`), though there is no empire left to revert.
If they hosted, the game ends for everybody ("Host empire lost the game!", `MMNHOLST`, or "Network connection lost.").

**Cause in the port.** The fallen player's machine leaves, and the port plays on without it, as meant. But a host who fell was treated like a host who is
lost: the last player left got the box for a lost connection. The port's own case, so its words are ours to choose, in both versions.

**Now.** The turn itself says it: "The empire SPIN01 has fallen. The game goes on without it." in the chat panel, to every other player, and no
"has disconnected" for that empire. If the fallen one hosted, the next player reads "You host the game now; it goes on as before.", also when alone, and the
chat panel opens as it does for any new host. No box. That others can join again is said only while somebody who can is away.
The SitRep has its own line, as before. A player who was already away when their empire fell is not told of again. A turn that decides the game says nothing: the end screen does.

**The fallen player** sees what they did: the movie, then the end screen "Your empire has fallen: Military Defeat", with the figures of their empire as it died
and HISTORY. OK, QUIT or Escape lead to the main menu. They cannot come back to that game, and hold nobody up. They keep their own saves, which open alone; the last one
shows the map of a dead empire, an earlier one can be played on.

No message changes, so `PROTOCOL` stays.

## 2. The money of a player who is away

From the saves, turn 88 (BOT3, played by the computer because its player was away):

| | AU |
|---|---|
| Treasury | 2,017 |
| Intelligence budget | -2,013 |
| Four spies put in training, at 150 | -600 |
| Grants to planets | -529 |
| Additional research | -184 |
| Maintenance of forces | -16 |
| *Before taxes (the save's own figure too)* | *-1,325* |
| Taxes and the Senate's dues | +890 |
| **Next turn** | **-435** |

Nothing is lost by a fault of the hand-over. It is the computer's ordinary budget (`0x61e6d0`), three things at once:

* **It spends all there is.** Its policy would have spent 1,160 AU. But its planets already spent more on the military than its footing allows, and then
  the original plans with everything: taxes and treasury, 2,892 AU.
* **Spies.** It had none and an enemy at the highest risk. Spy money is then a fifth of what is left, and one time in ten half of it more: 575 + 1,438 = 2,013, as in the save.
* **New spies cost twice**, and spy money that trains nobody is gone: the treasury pays the budget and then each recruit (bug 239). Only 600 of the 2,013 was used.

Without the one in ten the rest goes to planets and research instead: the savings are spent either way, in one turn.

**The original does the same.** The budget, the spy money and the double price are its own, checked against its saves
([`ai.md`](../reverse-engineering/ai.md), "The finance adviser"; [`spies.md`](../reverse-engineering/spies.md)), and a dropped player's empire is a computer's from
that turn (`0x4c6ac0`). Not watched with two originals. What differs is that there the player never comes back, so nobody saw the bill.

**Auto-run does it too**: from the turn the computer has the empire it makes the same budget. The player chose that.

**What else stays changed** after a player is back: the budget sliders (25.8%, 11.4%, 4.7% became 61.3%, 0%, 21.4%), the war footing, and the spies in training. Taxes did not change that turn.

So Original games keep it. In 1.3 it could be otherwise; the choices put to cthis:

* **A. As now.**
* **B. The computer looks after the empire.** While a player is away it gives all its orders, but plans its budget with its policy's target and never more than the
  turn's taxes, so the savings stay. The player's sliders and war footing come back with them.
* **C. Nobody orders for the first five turns.** The empire goes on as if its player had ended each turn without orders, with their own sliders; then the computer takes over as now. Nobody defends it meanwhile.

**Chosen by cthis (2027-01-02): B and C together**, for 1.3, as a plan row of its own (4.25, protocol 184, not built yet):

* **The first five turns away:** nothing of the player's government and none of their ships' orders change. Their own settings run on. Their defence is provided for: whoever
  attacks is fought by what they have there (ships, bases, troops), led by the computer in the turn's battles, without moving a ship on the map.
* **From the sixth turn:** the computer plays the empire, with limits on money: its policy's target at most, and never more than the turn's taxes. The savings stay.
* **When the player is back:** their sliders and war footing as they left them.

## Outcome

Fixed and tested: part 1. Part 2: no rule changed; a test holds the sums above (`a_computer_that_takes_over_spends_the_savings`).
