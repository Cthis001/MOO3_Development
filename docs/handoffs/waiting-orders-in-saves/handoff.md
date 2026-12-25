# Handoff: a save made before END TURN keeps the turn's orders (row 7.1), 2026-12-25

Status lives in [`docs/project-plan.md`](../../project-plan.md), row 7.1. Plan:
[`docs/plans/waiting-orders-in-saves.md`](../../plans/waiting-orders-in-saves.md).
How it works, network games included:
[`docs/decisions/save-format.md`](../../decisions/save-format.md), "Orders of a turn not ended".
PR 576.

This file holds only the last thread's notes; each thread replaces it. The one
before (queued areas, row 9.96) is in
[`docs/handoffs/queued-areas-planet-changes-hands/`](../../handoffs/queued-areas-planet-changes-hands/handoff.md):
its "Left" still stands, and so do the older handoffs it names, but for the
orders of a turn in a save.

## What this thread did

* `SaveGame::waiting`: the orders given since the last turn (save version 20,
  protocol 30, kept save `rules-30`). No turn rule changed.
* `Session::save` makes a save, `Session::keep` takes a record a game starts from.
  Do not set `Session::record` by hand, or the waiting orders are lost.
* A new order needs nothing here: whatever is queued is saved.
* A guest's save opens on the guest's own empire. RESUME GAME seats the host
  where the save was made and gives the orders to that empire's player alone.
* A turn lost with the host gives its orders back (`Session::not_played`).

## Checked in the running client

Windows, the real install. KLACKON turn 200: 24 orders in one turn (research, finance,
policies, a treaty offer, designs, a planet's tax, spending and queue, a new task
force under way), saved, closed, loaded: the same screens, none refused, and the
next autosave byte for byte that of the game never reloaded. Nine version 19 saves
behave as on main (seven load; two are refused by both). Two clients: the guest's
save alone, RESUME GAME and two turns in step, and the host closed in the middle of a turn.

## Left

* `moo3-headless --load` cannot open a game begun from an original save: it
  never read `SaveGame::original` and built a new galaxy (the KLACKON turn 203
  save stopped at turn 1 for this; one with no turn played went on in the wrong
  galaxy without a word). It now says so. To open them, share `start_state_from`
  of `moo3-client/src/main.rs`.
* The Master's Notes already seen are not carried into a game resumed over
  the network (`Joined` has no notes), so their boxes open again.
* Not seen in the client: the game going on alone when nobody can take over from
  a lost host (tests only), and spy recruiting orders in a save.
