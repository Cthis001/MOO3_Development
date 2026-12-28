# Handoff: rejoining a network game (row 4.18), 2026-12-28

Status lives in [`docs/project-plan.md`](../../project-plan.md).

## What this thread did

[Plan, causes and outcome](../../plans/rejoin-turn-and-name.md). No message and no turn rule changed, so the
protocol number stays.

* Who rejoins is told who has ended the turn, who left and who came back (`net::turn_so_far`).
* GAME OPTIONS hold in a network game, and saving them no longer loses the name, address, relay or last race.
  That was also why Master's Notes came back after a rejoin though DON'T SHOW was ticked.
* With more than one empire free, a name that is none of theirs is refused, and told whose are free.
* The map opens on the home star after a rejoin, also when the program was started straight on MULTI-PLAYER
  SETUP (`--multiplayer`); it was zoomed right out (`App::map_seen`).

## Left

* The name matched is the empire's. A player who typed another name for the empire on the race screen is
  offered their network name; with several empires free they are told which names to choose from.
* Two players of one name: the lobby calls the second "Ann 2", but their box offers "Ann".
* A player can come back only until the host ends its turn; then they have to try again after it.
* To be tried again on three PCs. Three windows on one PC, outside the repository: `MOO3_RE/rejoin/three.py`,
  then `host_back.py`; `zoom.py` for the map.
