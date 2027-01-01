# Handoff: a player back from another address can host next (row 4.18), 2026-12-31

## What this thread did

[Plan and what was seen](../../plans/back-from-another-address.md). `PROTOCOL` is 144 (145 is free); no turn rule changed, older saves load.

* **The gap was real.** A player who came back from another address (another computer, a new Wi-Fi address) and was next to host was
  looked for at the old address when the host was lost. Both who were left then played on alone.
* **Now the host tells everyone where a returned player is** (`Message::PlayerAt`), and a new host tells where those are who
  took over with it. A player on the host's own machine, whom the host sees at 127.0.0.1, is looked for where the host was.
* **A second cause of the same split, found by a test that failed now and then:** a host that leaves says goodbye to each player from a
  thread of its own. The first closes at once, and the host told the other "that player has left". If that one had just come
  back, each played on alone. Now all connections count as leaving before the first goodbye, and a machine that leaves says of nobody
  else that they have gone (`Farewell::say_all`, `Connection::send`). `two_players_just_back_go_on_in_one_game` and its like: 5
  of 150 runs failed before, none of 240 after.
* The original has no rule for it: its game ends with the host.
* Seen with three windows on this PC, old build and new, and in tests (`back_from_elsewhere`, `a_new_host_tells_where_the_others_are`).

## Left, as leads

* Read in the code, not played: the start message still names a player on the host's own machine as 127.0.0.1. If that one is next to
  host, players on other machines look for them on their own. Only for two players on one PC, until one of them comes back.
* Not played: three PCs.
* What [the thread on the Tania planets](../../handoffs/tania-owners/handoff.md), [the one on the fastest ships](../../handoffs/fastest-ships-first/handoff.md), [the one on a player just back](../../handoffs/rejoined-player-new-host/handoff.md) (but for
  the changed address), the threads before them and those they name list under "Left" stands.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* `MOO3_RE/back_elsewhere/many.sh EXE FILTER RUNS AT_ONCE` repeats a client test from a copied test exe: 2 failures in 100 do not show in one run.
* The address goes out as the player is let in (`Door::admit`), not with "is back" in `tell_seats`: one who goes and comes back within one
  look at the table is in neither list there.
* `MOO3_RE/back_elsewhere/be.py TAG [turn]` (WHICH=old or new) plays it in three windows on port 25811, about 3 minutes; `way.py` gives
  the second player a first address (127.0.0.9) at which nobody hosts later. Look at the `3back` picture before believing a run.
