# Plan: why a woken host's test was told nothing (row 4.20)

In the checks of build 9dd19836 `a_woken_host_looks_for_its_players_once` failed in repeat 21 of 30, after 20 passes: "not told: []" after 60 seconds.
The question was whether a player can be hit, or only the test.

## Steps

1. Make the unchanged test fail at will, and have it say what the host did.
2. Decide from that whether the game or the test is at fault, and fix that one.
3. Look for the same fault in the other tests of `net.rs`.
4. Check that they pass where the old ones fail. Handoff.

## Cause

**Only the test is at fault.** Its host has port 0's answer: a number the system picks. In the test's first step the player goes, so the host shuts its
door and asks for 15 seconds whether somebody now hosts at that number, as it should after a sleep. The number is free meanwhile, and the
system gives it to the next test or program that asks for any port. That one answers, so the host takes it for the game its player went on
with, and its network game stops with "the others went on without this computer". The test only waited for news, which never comes then.

How it was shown, on Linux with the test as it was:

| Port numbers the system may hand out | What ran | Result |
|---|---|---|
| 28,232 (as usual) | the test alone | passes in 15 s |
| 1,000 | the 65 tests of `net.rs` that begin with `a_` | 64 pass, this one fails with "not told: []" |
| 300 | the test, and a program that keeps asking for ports | fails the same way; asked why, the host says "the others went on without this computer" |

On Windows the system has 16,384 such numbers, so it has to be a rare chance there. That run itself could not be looked at again: that it
failed in this way is concluded from the same words, not seen.

**In a game** the host looks at the game's own port on its players' computers, which no system hands out, and a host that finds somebody there is told so
in the box "Network connection lost.". So no player is affected.

**The first guess was wrong**: that PR 910's minute for a silent player (15 seconds before) lets the test run out of time. In this test the player's
connection closes, which counts at once.

## Fix

* `own_port` in the tests of `net.rs` gives each game a port from 26000 to 31999, which Windows, Linux and macOS do not hand out. All tests there
  that open a port themselves use it, as many shut a door and look who answers.
* The test fails at once with the host's reason if its game stops.

No message, no turn rule and nothing of the game itself changed.
