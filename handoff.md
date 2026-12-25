# Handoff: Multi-player Setup is LAN and IP Address only (row 9.67), 2026-12-25

Status lives in [`docs/project-plan.md`](docs/project-plan.md), row 9.67. The decision:
[`docs/design/internet-play.md`](docs/design/internet-play.md), first paragraph.

This file holds only the last thread's notes; each thread replaces it. The one
before (orders of a turn in a save, row 7.1) is in
[`docs/handoffs/waiting-orders-in-saves/`](docs/handoffs/waiting-orders-in-saves/handoff.md):
its "Left" still stands, and so do the older handoffs it names.

## What this thread did

* cthis's decision: TCP/IP only, players open their own ports; the relay, Discord
  and Steam are on hold until a requirement forces a change.
* Multi-player Setup hides "Room code" (`setup::ROOM_CODES` is false). The relay's
  code and tests stay.
* After CREATE, the message box tells the host to open TCP port 25711 on the
  router and firewall, and that the next host needs it open too.

## Left

* Nothing on row 9.67 while it is on hold.
* The message box does not wrap long lines (`Setup::say`): keep new lines short.
