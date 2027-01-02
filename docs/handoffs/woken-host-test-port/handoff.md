# Handoff: a woken host's test was told nothing (row 4.20), 2027-01-02

## What this thread did

[Plan, cause and proof](../../plans/woken-host-test-port.md). `a_woken_host_looks_for_its_players_once` failed once in 30 repeats on build 9dd19836.
It was the test's fault, and no player is affected. Only tests changed, `PROTOCOL` stays.

* The test's host looked for its players at a port number the system had given to another test meanwhile. That one answered, and counted as the
  players' new game.
* Tests in `net.rs` now get their ports from `own_port`, out of the range the system hands out. With only 200 numbers in that range all 87 network
  tests pass; before, several failed.

## Left, as a lead

* Read in the code, not seen: if a player comes back in the very moment a woken host has looked and opened its door again, the host still counts
  as just woken. Should that player leave within the minute, it looks for 15 seconds once more before it tells. Nothing is lost by it.

## Traps

* A new test that shuts a door or lets go of a port and looks there again takes it from `own_port`, never from port 0.
* To find such tests on Linux: run them in a network of their own (`unshare -n`, then switch `lo` on) with a few hundred numbers in
  `/proc/sys/net/ipv4/ip_local_port_range`. Below about 200 they run out of ports and fail for that.
