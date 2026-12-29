# Handoff: a woken player and a host that is just leaving (row 4.20), 2026-12-29

Status lives in [`docs/project-plan.md`](../../project-plan.md).

## What this thread did

[Plan and causes](../../plans/leaving-host.md). Client `net.rs` only; no message or turn rule changed, so the protocol number stays.

* `a_woken_player_takes_over_with_the_others` failed once on GitHub's Windows machine. **The game was at fault**: a host that left
  hung up on its players before it shut its door. A player just woken knocked in between, took the host for one that plays
  on, and its network game ended with "the others went on without this computer".
* A leaving host now shuts its door first, and an answer to a knock counts only if there is one again a second later. That holds for
  ports and relays, for woken guests and woken hosts.
* `a_host_that_slept_and_was_not_replaced_plays_on` failed once on the build PC with the same message. Most likely, not proven: **a knock
  at a closed port of the same PC can meet itself** (2 of 13,288 did), as the system calls from the very port it calls. Such a
  connection no longer counts, for a knock or for joining (`moo3_net::conn::met_itself`).
* The other sleep and wake tests were read for the same weakness and repeated under load. The two that knock at a relay's room got more
  time for a busy relay.

## Left

* One of about 470 passing runs of that test took 18 seconds instead of 10. It was not seen again and is not explained.
* A real sleep between two PCs is still to be tried ([the woken guest](../guest-slept/handoff.md)).

## Traps

* Load on all 20 processors did not bring this out (120 old runs passed). **Two processors for 12 copies and 4 busy loops did**: 14 of
  36 old runs failed. Pin the processors (`SetProcessAffinityMask`; children inherit it) before believing that a network test is sound.
* Windows gives out ports in turn, so a freed one comes back only after about 16,000 others: "another test took the port" is rarely
  the cause of a failure within seconds.
