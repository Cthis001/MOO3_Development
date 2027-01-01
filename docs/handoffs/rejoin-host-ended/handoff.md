# Handoff: a player who comes back is let in while the host waits (row 4.12), 2026-12-31

## What this thread did

[Plan and cause](../../plans/rejoin-host-ended.md). `PROTOCOL`, the messages and the turn rules are as they were; older saves load.

* **The fault QA saw on two PCs was real.** Once the host had ended its turn, its game thread waited in `gather_commits` for the other
  players and asked the door no more. Who came back then waited for the next turn.
* **Now the host lets them in while it waits** (`BattleSide::let_in`, `turn::seat_returned`). They hear who has ended the turn, the host
  too, and play it with the others. What they had ended before they left counts no more, at the host and on the waiting screens.
* The LAN list counts who is there during that wait too; it went on saying "3 of 3".
* "Joined ... Waiting for the host to launch." is said only once the host speaks as a lobby does. A game under way lets in or refuses,
  and said it before the refusal.

## Left, as leads

* Who comes back while the turn's battles are fought, or its figures worked out, still waits for the next turn: its orders are set.
* Not played: two PCs again, and a turn with a time limit. Each machine counts its own time, so who comes back has the whole of it.
* What [the thread on a changed address](../back-from-another-address/handoff.md) and those it names list under "Left" stands.

## Traps

* Who is let in during a turn must be told to `Leaving` and `Players` as well, or the host's goodbye does not reach them.
* `MOO3_RE/rejoin_host_ended/live/rh.py TAG` (WHICH=old or new) plays it in three windows on port 25811, about a minute. It waits for what
  the windows show.
