# Plan: a host whose computer slept learns that the others play on (row 4.17)

QA between two PCs, build 122077ed (2026-12-28).

## What is wrong

The host slept for 90 seconds. The guest gave it up after 60, took over as host and played on, which
is by design (4.15). The woken host was only told that the guest "has disconnected": it went on as
if nobody else were there, and offered its copy on the local network beside the guest's.

`Connection::given_up` (4.15) is asked by guests only. A host takes every lost player for one who left.

## What a woken host gets

The original has nothing to follow: there the game is lost with its host. The host is treated as a woken
guest is. Its network game ends, with the box "Network connection lost." and the same three lines: the
others play on without it, how to join them again, and that its own copy goes on alone.

The other way, taking the players back into the host's copy, was not chosen: they have played on, perhaps
several turns, and their new host has the game everyone else is in.

That needs somebody who did take over. If nobody did (every guest had left, or crashed), the host keeps
its game and stays open for them.

## Steps

1. The turn thread knows whether this machine stood still, whoever hosts (`moo3_net::Awake`).
2. A host that stood still and has lost its last player looks for them: it shuts its own port or room and
   leaves the local network's list, then knocks for up to 15 seconds where its players were, or at the
   room. If somebody answers, it was given up. If not, it opens again.
3. In a turn, the same is asked as the last player is lost, before the turn is played (`BattleSide::alone`),
   and once more after it. A turn played while the others went on is not kept; its orders are.
4. A player left alone who could not open the game (the sleeping host's room is still open at the
   relay, or both are on one PC) tries again now and then, so that the woken host finds them.
5. Tests, two windows, protocol document, plan row, handoff.

No message and no turn rule changes, so `PROTOCOL` stays.
