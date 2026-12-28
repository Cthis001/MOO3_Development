# Handoff: ships close up after losses (row 8.1), 2026-12-28

Status lives in [`docs/project-plan.md`](../../project-plan.md). What the root
[`handoff.md`](../../../handoff.md) and the handoffs it names list under "Left" still stands, apart from
"ships do not close up after losses", which is done here.

## What this thread did

[Plan and measurements](../../plans/8.1-ships-close-up.md). Drawing only (`moo3_client::ranks`): the
original's rules know a task force's middle and not where its ships are, so there is no new protocol
and no battle changes.

* When a wreck and its last explosion are gone, the rest of its ring get new places evenly round the
  same circle, in the order they stood in.
* Each ship flies to its place by itself, nose first, as in the original. In a moving task force
  that leaves the ships a second's way behind its middle; they used to be fixed to it.
* A ring's last ship is at -y, not +y. That turns rings of an odd number round.

## Good to know

* Scratch outside the repository: `MOO3_RE/close81`. `runs.py SEED` fights Tania in the original with
  other dice, `rec.py` records where every ship stands, `relay.py` and `chk.py` compare that with the
  port's rule. `orig.py` needs a fresh copy of the install in `close81/orig`, with its `.bik` movies
  moved away, or the script waits at the opening movie.

## Left

* A shot or missile still on its way to a wreck keeps it in its ring a little longer in the original.
  The port goes by the wreck and its explosions alone.
* The rest of what [a fleet lasts](../fleet-lasts/handoff.md) lists.
