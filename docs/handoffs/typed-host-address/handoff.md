# Handoff: typing a host's address (row 4.16), 2026-12-27

Status lives in [`docs/project-plan.md`](../../project-plan.md).

## What this thread did

[Plan and outcome](../../plans/typed-host-address.md); the rules are in
[ui-layouts.md](../../reverse-engineering/ui-layouts.md), "Multi-player setup". Only the client changed:
`setup.rs` (keys, clicks, the list) and the new `search.rs` (a search every 2.5 seconds, on a thread).

* The player notes (`tools/package/README.txt`) say how to join and what a firewall must let in.

## Left

* Joining over an address already there takes work, as in the original: each box is emptied and typed by
  itself. Points that move on would be a wish for later, not a fault.
* In the original Shift+Tab goes round the boxes backwards (`0x730570`); the port has no Shift+Tab.
* The original lights SEND MESSAGE while it only searches; the port greys it until a game is hosted or
  joined.
* Scripts, outside the repository: `MOO3_RE/mpaddr` (`orig.py` with `a2.py` to `a8.py` drive the
  original, `fake.py` answers it as a host, `port.py` with `p1.py` the port's window). The copy of the game
  was deleted: copy the install to `orig/` and patch it again as `patch.py` does.
