# Handoff: a host whose computer slept learns that the others play on (row 4.17), 2026-12-28

Status lives in [`docs/project-plan.md`](../../project-plan.md).

## What this thread did

[Plan and reasons](../../plans/host-slept.md); how it works is in
[multiplayer-protocol.md](../../design/multiplayer-protocol.md). No message and no turn rule changed, so the
protocol number stays.

* **A woken host whose players took over** is treated as a woken guest is (4.15): the box "Network connection
  lost.", the same three lines, and its copy is no longer offered on the network. The players' game is the one
  that has gone on, so the host joins that.
* **Where nobody took over** the host keeps its game, says that it was away, and takes players again.
* To know which, it shuts its own door and knocks for up to 15 seconds where its players were (`Door::went_on`).
* **A player left alone who could not open the game** tries again about every second (`Entrance::Shut`).

## Left

* A real sleep of the host between two PCs has to be tried again.
* A host cut off from the network for over a minute without sleeping (a pulled cable) is still not told:
  only a machine that stood still looks for its players (`Awake`).
* With three or more players, a host that wakes just as the first of them gives it up can keep one of
  the others while the first plays on alone.
* A host whose game is stopped but whose PC still answers (a frozen program, not a sleep) looks alive to its
  guest, which then takes itself for the one given up. There is one game on the network either way.
* Two windows with a host that sleeps, outside the repository: `MOO3_RE/host_slept/hs.py` (needs a client built
  on another port, as a real game may hold 25711).
