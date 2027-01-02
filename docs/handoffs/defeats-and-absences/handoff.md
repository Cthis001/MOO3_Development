# Handoff: defeats and absences in network games (row 4.24), 2027-01-02

## What this thread did

[Plan](../../plans/defeats-and-absences.md). Client only for what changed: no protocol number, no turn rule, no new kept save.

* **A player who is defeated is no lost connection.** `moo3_client::chat::fell` compares the state before and after the turn; the chat panel says "The empire
  SPIN01 has fallen. The game goes on without it." to all others. `Hud::player_left` says nothing of an empire that has fallen.
* **A host who falls.** `TakenOver::tell` sends `News::Hosts` and not `News::Alone`, so the last player reads "You host the game now; it goes on as before." and
  no box. `News::Open` ("The other players can join it again") comes only where somebody living is away (`Door::awaits`).
* **The savings of a player who is away** (2,017 AU to -435 in one turn): added up to the AU from QA's saves. It is the original's own budget for a computer: all there is,
  2,013 of it for spies, and 600 more for the same spies (new entry 239 in [original-bugs.md](../../original-bugs.md)). Nothing changed. Auto-run does the same.

## Chosen by cthis, to be built (row 4.25, protocol 184)

In 1.3 a player who is away keeps their government and ship orders for five turns, and attacks are fought for them; then the computer plays within its policy and the
turn's taxes. Sliders and war footing come back with the player. [The design](../../plans/defeats-and-absences.md), "Chosen by cthis". Start in `SetController`
(`moo3-sim/src/state.rs`, `apply_orders`), `finance_ai::plan` and `moo3-net`'s `host_turn_fought`. 1.3 also fixes bug 239 (row 10.51): spies are paid once, and unused spy money stays.

## Checked

* Tests: a fallen guest, a fallen host with two and with one left, the words in the chat panel, the sums of the budget.
* **Not seen in two windows**: the cloud has no original files. Steps 1 and 2 matter most.

## QA, two windows

Both on a build with this change; once in a 1.3 game, and steps 1 and 2 also in an Original one. The save `duel_last_b` (turn 104, before the landing: `duel_prebattle`) will do.

1. **The host falls.** The other player takes the host's last planet. Winner: movie or SitRep as before; no box "Network connection lost."; the chat panel is open and reads
   "The empire ... has fallen. The game goes on without it." and "You host the game now; it goes on as before."; no "has disconnected" now or on the next turn.
   END TURN twice: the game goes on against the computers.
2. **The fallen player's window**: movie, "Your empire has fallen: Military Defeat", HISTORY opens, OK leads to the main menu, no box there. Joining again is refused with "has fallen".
3. **The guest falls** (swap the sides as the save is resumed): the host reads only the first line, its chat tab blinks, and nobody is waited for.
4. **Three players**, one falls: both others read the line, once. If it was the host, one reads "You host the game now" and the other who hosts.
5. **A real loss still tells**: kill the window of a player who stands. A guest: "has disconnected. Empire is reverting to AI control." The host, with one left: the box.
6. **Away, then fallen**: kill the host's window (no fall), play on, let their empire fall to you: no line in the chat panel, only the SitRep's.
7. The money of step 2 of the plan is NOT a bug to report again: a computer spends the savings in its first turn.

## Left, as leads

* A host who is lost in the middle of the very turn in which their empire falls, before the others have its orders, is still told as "has disconnected".
* A fallen player who loads their own last save alone gets the map of a dead empire, as before.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).
