# Handoff: a host that leaves on purpose says so (row 4.20), 2026-12-30

## What this thread did

[Plan and outcome](../../plans/host-says-goodbye.md), pull request 837. The other way round of the thread before: a player whose computer had just stood still
heard up to 15 seconds late that the host had left, as a host that quit only closed its connections.

* A host whose player quits or goes to another game shuts its door and sends every player `PlayerLeft` for its own empire (`Leaving` in the client's `net.rs`,
  `conn::Farewell`). It looks for nobody any more.
* A guest that hears it does not look for that host. Alone it plays on at once. With a third player it still looks for *them*, as they may have taken
  over while it stood still.
* It no longer stops with "the others went on without this computer" when the old host's program answers at the same port with another game.
* `Connection` itself knows a goodbye now, on both sides (`plays_with`, `goodbye`), and sends nothing to a machine whose goodbye waits to be read.
* No turn rule and no message changed; the protocol number stays.

**The open question of PR 835 is settled: it is not why the older tests of a woken player fail under load.** Old and new, side by side, fail equally often
(the plan has the counts).

## Checked

* Two windows, guest stopped for 12 seconds: told 1.3 seconds after the host quits, 18.2 with the old build. A host that is killed still costs the search (18.5).
* The two new tests fail with the host's goodbye taken out. Network tests of both crates, and the tests of leaving, of hosts and of players 8 at a time under `starve.py`.

## Left

* Under heavy load a relay takes so long that a woken player's 60 seconds run out, or players who take over miss each other in their 15. It touches mostly
  relay games, which are on hold, and was so before 835.
* A host that crashes or is killed after a guest's stop still costs the search, and so does one that had given the guest up before it quit.
* A host whose player quits while a guest's computer stands still waits up to 2 seconds for it before the program ends, as a leaving guest does.
* Not tried between two PCs with a real sleep, nor through a relay; three players only in tests.
* What [the thread before](../goodbye-after-a-stop/handoff.md) lists under "Left" stands but for its first point. The ordered list of what
  comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* Copies of a test in one `starve.py` run pass or fail together, as one hold-up of the PC hits them all. So count runs, not copies: one set of 6 pairs of runs
  said 18 against 6, and 24 pairs said there is no difference. `MOO3_RE/hostbye/pairs.py` runs old and new side by side, `runs.py` lists each run.
* Three pairs of `starve.py` at once take 12 of the PC's 20 processors. More than that and everything else on it stalls, the two windows' clicks too.
* `MOO3_RE/hostbye/win/hb.py CASE TAG` plays the host's leaving in two windows (test build on port 25811): `after`, `during`, `kill`, `plain`.
