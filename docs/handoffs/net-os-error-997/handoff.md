# Handoff: network games stopping with "os error 997" (row 4.13), 2026-12-25

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](../../project-plan.md). The handoffs before
([computer players' races](../computer-players-races/handoff.md),
[attacks and relations](../attacks-and-relations/handoff.md),
[scrolling panes](../scroll-pane-heights/handoff.md),
[buildings by a cut code](../building-tag-names/handoff.md),
[the Senate's start](../senate-start/handoff.md),
[an orbital's details](../orbital-details/handoff.md),
[a lost defence](../lost-defence-sitrep/handoff.md),
[star names](../star-names-lost-contact/handoff.md),
[stray marks](../diplomacy-stray-marks/handoff.md),
[the gift's message](../gift-message/handoff.md),
[battles called off](../called-off-battles-network/handoff.md),
[the wheel](../wheel-distance/handoff.md),
[first contact](../first-contact/handoff.md),
[DEA figures](../dea-output-figures/handoff.md)) still stand for
what they list under "Left", as do the older ones they name.

## What this thread did

Cause, measurements and outcome:
[`docs/plans/net-os-error-997.md`](../../plans/net-os-error-997.md).

* On Windows a read or peek whose socket timeout runs out just as something
  arrives can fail with 997, and a read then loses what arrived. The game took
  it for a lost connection, in real games as in the test.
* `crates/moo3-net/src/wait.rs` waits without a socket timeout (`readable`,
  `Timed`); connections, the relay and the LAN search all use it. Clippy
  refuses `set_read_timeout` and `set_write_timeout` everywhere.
* "Four machines play in step over sockets" failing on Windows is no longer
  something to rerun: a failure there is new.

## Left

* Not tried between two PCs, only on one PC's own sockets and in CI.
